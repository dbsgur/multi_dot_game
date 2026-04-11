use std::collections::HashMap;

use protocol::{ItemStack, boon, slot};

use super::*;
use crate::player::{CharacterSave, WEAPON_KINDS};
use crate::rng::Rng;
use crate::world::testing::{is_ultimate, random_skill};

/// 아무나 들어오고, 나가고, 싸우고, 도와도 보스에 대해 언제나 맞아야 하는 것들.
#[test]
fn random_fights_never_break_the_rules() {
    let (fallen, ultimates) = (0..3)
        .map(fight)
        .fold((0, 0), |all, one| (all.0 + one.0, all.1 + one.1));
    assert!(fallen > 10, "쓰러진 보스 {fallen}");
    assert!(ultimates > 50, "필살기 {ultimates}");
}

/// (쓰러진 보스, 나간 필살기)의 수를 돌려준다.
fn fight(seed: u64) -> (usize, usize) {
    let mut rng = Rng::new(seed);
    let mut sim = Sim::new();
    let rules = &GameData::load().boss;
    for _ in 0..60 {
        let near = |at: i16, rng: &mut Rng| at - 15 + rng.below(31) as i16;
        let (x, y) = (near(ALTAR.x, &mut rng), near(ALTAR.y, &mut rng).min(254));
        if (x, y) != (ALTAR.x, ALTAR.y) {
            sim.wall(x, y);
        }
    }
    let mut online: Vec<u16> = Vec::new();
    let mut offline: Vec<CharacterSave> = (0..40)
        .map(|i| CharacterSave {
            level: match rng.below(4) {
                0 => 30,
                _ => 1 + rng.below(30) as u8,
            },
            focus: crate::Focus {
                counts: [rng.below(10).min(6) as u8; 9],
                band: 0,
            },
            boons: crate::Boons {
                powers: std::array::from_fn(|_| rng.below(30) as u16),
                ..crate::Boons::default()
            },
            ..CharacterSave::new_guest(
                format!("p{i}"),
                1 + rng.below(usize::from(WEAPON_KINDS)) as u8,
            )
        })
        .collect();
    for save in &mut offline {
        // 공격력 은혜가 다른 무기로 바꿔 가며 싸운다.
        let other = GameData::load().starter(1 + rng.below(9) as u8).id;
        save.items.push(ItemStack {
            uid: 2,
            item: other,
            plus: 0,
            slot: slot::SPARE,
        });
        save.next_uid = 3;
    }
    let mut rebirths = 0;
    // 화면이 아는 점수. 보스가 없어지면 잊는다.
    let mut shown: HashMap<u16, u8> = HashMap::new();
    let (mut fallen, mut ultimates) = (0, 0);
    summon(&mut sim);

    for round in 0..2000 {
        let alive = sim.world.boss.since.is_some();
        if !offline.is_empty() && rng.below(4) == 0 {
            let mut save = offline.swap_remove(rng.below(offline.len()));
            let near = |at: i16, rng: &mut Rng| at - 20 + rng.below(41) as i16;
            save.pos = Some(Pos::new(near(ALTAR.x, &mut rng), near(ALTAR.y, &mut rng)));
            save.hp = u32::MAX;
            online.push(sim.join(save));
        }
        if rng.below(30) == 0 && !online.is_empty() {
            let id = online.swap_remove(rng.below(online.len()));
            shown.remove(&id);
            offline.push(sim.leave(id));
        }
        // 봇들만으로는 오래 걸리므로 가끔 크게 다치게 한다.
        if sim.world.boss.since.is_some() && rng.below(40) == 0 && !online.is_empty() {
            let id = online[rng.below(online.len())];
            hit(&mut sim, id, 60_000);
        }
        if sim.world.boss.since.is_none() && rng.below(100) == 0 {
            sim.world.boss.comes_after(round + 10);
        }
        let target = boss(&sim).id;
        for &id in &online {
            // 쓰러져 마을로 간 사람을 다시 보스 가까이 데려온다.
            if zone_at(sim.player(id).pos).is_safe() {
                let near = |at: i16, rng: &mut Rng| at - 6 + rng.below(13) as i16;
                let (x, y) = (near(ALTAR.x, &mut rng), near(ALTAR.y, &mut rng));
                put(&mut sim, id, x, y);
            }
            let fighter = sim.player(id);
            if fighter.level == 30 && !fighter.is_dead() && rng.below(200) == 0 {
                // 마을에 가서 환생하고 다음 틱에 돌아온다.
                let weapon = sim.player(id).bag.weapon().id;
                put(&mut sim, id, 128, 128);
                sim.rebirth(id, boon::POWER, weapon);
                assert_eq!(sim.player(id).level, 1);
                rebirths += 1;
            }
            match rng.below(9) {
                0..2 => sim.step(id, round as u16, rng.below(4) as u8),
                2..5 => sim.attack(id, target),
                5 => {
                    let weapon = sim.player(id).bag.weapon().id;
                    let skill = random_skill(&mut rng, weapon);
                    let friend = online[rng.below(online.len())];
                    sim.skill(id, skill, [target, friend][rng.below(2)]);
                }
                6 => sim.swap(id),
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
                    ServerMsg::SkillFx { src, skill, .. } if src == id && is_ultimate(skill) => {
                        ultimates += 1;
                    }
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
    assert!(rebirths > 0);
    (fallen, ultimates)
}
