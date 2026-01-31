use std::collections::HashMap;

use super::*;
use crate::player::{CharacterSave, WEAPON_KINDS};
use crate::rng::Rng;

/// 아무나 들어오고, 나가고, 싸우고, 도와도 보스에 대해 언제나 맞아야 하는 것들.
#[test]
fn random_fights_never_break_the_rules() {
    let mut fallen = 0;
    for seed in 0..3 {
        fallen += fight(seed);
    }
    assert!(fallen > 10, "쓰러진 보스 {fallen}");
}

/// 쓰러진 보스의 수를 돌려준다.
fn fight(seed: u64) -> usize {
    let mut rng = Rng::new(seed);
    let mut sim = Sim::new();
    let rules = &GameData::load().boss;
    for _ in 0..60 {
        let near = |at: u8, rng: &mut Rng| at - 15 + rng.below(31) as u8;
        let (x, y) = (near(ALTAR.x, &mut rng), near(ALTAR.y, &mut rng).min(254));
        if (x, y) != (ALTAR.x, ALTAR.y) {
            sim.wall(x, y);
        }
    }
    let mut online: Vec<u16> = Vec::new();
    let mut offline: Vec<CharacterSave> = (0..40)
        .map(|i| CharacterSave {
            level: 1 + rng.below(30) as u8,
            focus: crate::Focus {
                counts: [rng.below(4) as u8; 9],
                band: 0,
            },
            ..CharacterSave::new_guest(
                format!("p{i}"),
                1 + rng.below(usize::from(WEAPON_KINDS)) as u8,
            )
        })
        .collect();
    // 화면이 아는 점수. 보스가 없어지면 잊는다.
    let mut shown: HashMap<u16, u8> = HashMap::new();
    let mut fallen = 0;
    summon(&mut sim);

    for round in 0..2000 {
        let alive = sim.world.boss.since.is_some();
        if !offline.is_empty() && rng.below(4) == 0 {
            let mut save = offline.swap_remove(rng.below(offline.len()));
            let near = |at: u8, rng: &mut Rng| at.saturating_add(rng.below(41) as u8) - 20;
            save.pos = Some(Pos::new(near(ALTAR.x, &mut rng), near(ALTAR.y, &mut rng)));
            save.hp = u16::MAX;
            online.push(sim.join(save));
        }
        if rng.below(30) == 0 && !online.is_empty() {
            let id = online.swap_remove(rng.below(online.len()));
            shown.remove(&id);
            offline.push(sim.leave(id));
        }
        // 봇들만으로는 오래 걸리므로 가끔 크게 다치게 한다.
        if sim.world.boss.since.is_some() && rng.below(60) == 0 && !online.is_empty() {
            let id = online[rng.below(online.len())];
            hit(&mut sim, id, 60_000);
        }
        if sim.world.boss.since.is_none() && rng.below(100) == 0 {
            sim.world.boss.comes_after(round + 10);
        }
        let target = boss(&sim).id;
        for &id in &online {
            // 쓰러져 마을로 간 사람을 다시 보스 가까이 데려온다.
            if zone_at(sim.player(id).pos) == Zone::Town {
                let near = |at: u8, rng: &mut Rng| at - 6 + rng.below(13) as u8;
                let (x, y) = (near(ALTAR.x, &mut rng), near(ALTAR.y, &mut rng));
                put(&mut sim, id, x, y);
            }
            match rng.below(8) {
                0..2 => sim.step(id, round as u16, rng.below(4) as u8),
                2..5 => sim.attack(id, target),
                5 => {
                    let weapon = sim.player(id).bag.weapon().id;
                    let skill = (weapon - 1) * 8 + rng.below(8) as u8 + 1;
                    let friend = online[rng.below(online.len())];
                    sim.skill(id, skill, [target, friend][rng.below(2)]);
                }
                _ => {}
            }
        }

        sim.advance();
        for &id in &online {
            for msg in sim.last(id) {
                match *msg {
                    ServerMsg::BossPoints { points, .. } => drop(shown.insert(id, points)),
                    ServerMsg::Boss {
                        state: boss_state::WAITING,
                        ..
                    } => drop(shown.remove(&id)),
                    _ => {}
                }
            }
        }
        fallen += usize::from(alive && sim.world.boss.since.is_none());

        crate::monster::tests::check_tiles(&sim.world);
        let fighters = &sim.world.boss.fighters;
        for &id in &online {
            let points = fighters.points(&name_key(sim.world.name(id).unwrap()));
            let known = shown.get(&id).copied().unwrap_or(0);
            assert_eq!(known, points.unwrap_or(0), "seed {seed} round {round}");
            assert!(known <= rules.reward_min_windows);
        }
        if sim.world.boss.since.is_none() {
            assert_eq!(fighters.active().count(), 0);
            continue;
        }
        let boss = boss(&sim);
        assert!(boss.can_be_hurt());
        assert_eq!(boss.max_hp, fighters.boss_hp(rules));
        assert!(boss.pos.distance(ALTAR) <= rules.roam_radius);
        for &id in &online {
            if let Some(seen) = sim.clients[&id].others.get(&boss.id) {
                assert_eq!((seen.pos, seen.hp_pct), (boss.pos, boss.hp_pct()));
            }
        }
    }
    fallen
}
