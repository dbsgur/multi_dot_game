use std::collections::HashMap;

use protocol::ItemStack;

use super::*;
use crate::focus::Focus;
use crate::growth::{self, MAX_LEVEL, exp_need};
use crate::monster::Mood;
use crate::rebirth::Boons;

/// 실제 맵에서 아무 요청이나 마구 보내도 지켜져야 하는 것들.
#[test]
fn random_requests_never_break_the_world() {
    for (seed, churn) in [(1, false), (2, true)] {
        fuzz(seed, churn);
    }
}

fn fuzz(seed: u64, churn: bool) {
    let bytes =
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin")).unwrap();
    let config = Config {
        max_players: 60,
        seed,
        boss_first_ticks: None,
    };
    let mut world = World::new(config, Map::load(&bytes).unwrap());
    let mut rng = Rng::new(seed);
    world.tick(|_, _| {});

    let mut ids: Vec<u16> = Vec::new();
    let mut progress: HashMap<u16, u32> = HashMap::new();
    let (mut kills, mut deaths) = (0, 0);
    for round in 0..4000 {
        if ids.len() < 40 {
            let id = world
                .join(random_save(&world, &mut rng, round, churn))
                .unwrap();
            ids.push(id);
            progress.insert(id, progress_of(&world, id));
        }
        if churn && rng.below(20) == 0 {
            let id = ids.swap_remove(rng.below(ids.len()));
            progress.remove(&id);
            let save = world.leave(id).unwrap();
            assert_eq!(world.save(id), None);
            assert!(save.level <= MAX_LEVEL);
        }
        for &id in &ids {
            for _ in 0..rng.below(3) {
                let target = nearby_target(&world, id, &mut rng);
                world.handle(id, random_request(&mut rng, target));
            }
        }

        let mut told = HashMap::new();
        world.tick(|id, output| {
            let Some(frame) = output.single_frame() else {
                return;
            };
            let (_, msgs) = protocol::decode_frame(&frame).unwrap();
            for msg in msgs {
                match msg {
                    ServerMsg::Reward { exp, .. } => {
                        *told.entry(id).or_insert(0) += exp;
                    }
                    ServerMsg::Death { id: dead } if dead == id => deaths += 1,
                    _ => {}
                }
            }
        });

        // 한 사람은 한 마리에 100%까지만 받는다.
        let tick = world.tick;
        let fallen = world.monsters.all.iter().filter_map(|monster| {
            let kind = &world.data.monsters[monster.kind];
            (monster.mood
                == Mood::Dead {
                    respawn_at: tick + kind.respawn_ticks,
                })
            .then(|| growth::exp_of(kind.level))
        });
        let worth: Vec<u32> = fallen.collect();
        kills += worth.len();
        let worth: u32 = worth.iter().sum();
        assert!(told.values().all(|&exp| exp <= worth), "{told:?} {worth}");
        if !churn {
            assert!(worth == 0 || !told.is_empty(), "아무도 받지 못함");
        }

        crate::monster::tests::check_tiles(&world);
        for &id in &ids {
            let player = world.players[usize::from(world.slot(id).unwrap())]
                .as_ref()
                .unwrap();
            assert!(player.hp <= player.stats.max_hp && player.mp <= player.stats.max_mp);
            assert_eq!(player.hp == 0, player.is_dead());
            assert!(world.map.is_walkable(player.pos));
            assert!(player.level == MAX_LEVEL || player.exp < exp_need(player.level));
            check_gear(player);

            // 받았다고 알린 만큼만 늘고, 죽은 틱에만 줄 수 있다.
            let now = progress_of(&world, id);
            let expected = progress[&id] + told.get(&id).copied().unwrap_or(0);
            let died_now = player.revive_at == Some(tick + 30);
            assert!(
                now == expected || (died_now && now < expected) || player.level == MAX_LEVEL,
                "{expected} {now}"
            );
            progress.insert(id, now);
        }
    }
    assert!(kills > 50 && deaths > 10, "잡음 {kills}, 죽음 {deaths}");
}

#[test]
fn the_same_seed_and_requests_replay_exactly() {
    let play = || {
        let mut rng = Rng::new(3);
        let mut sim = Sim::with_monsters(&[(1, 90, 90), (4, 70, 70), (7, 30, 30), (5, 60, 60)]);
        let mut frames = Vec::new();
        for (i, (x, y)) in [(91, 90), (69, 70), (31, 30), (60, 61)].iter().enumerate() {
            let gear = [(13 + 6 * i as u8, slot::MAIN), (1, slot::SPARE)];
            sim.join_with(&format!("p{i}"), 20, &gear, *x, *y);
        }
        let ids: Vec<u16> = (5..9).collect();
        for _ in 0..1500 {
            for &id in &ids {
                let target = nearby_target(&sim.world, id, &mut rng);
                sim.world.handle(id, random_request(&mut rng, target));
            }
            sim.world
                .tick(|id, output| frames.push((id, output.single_frame())));
        }
        frames
    };
    assert!(play() == play());
}

/// 장비에 대해 언제나 맞아야 하는 것.
pub(super) fn check_gear(player: &Player) {
    let items = player.bag.items();
    for (i, stack) in items.iter().enumerate() {
        let item = GameData::load().item(stack.item).unwrap();
        assert!(stack.slot == slot::BAG || (item.fits(stack.slot) && item.level <= player.level));
        assert!(stack.uid < player.bag.next_uid());
        for other in &items[..i] {
            assert_ne!(other.uid, stack.uid, "번호가 겹침");
            assert!(
                stack.slot == slot::BAG || stack.slot != other.slot,
                "한 칸에 둘"
            );
        }
    }
    assert_eq!(
        player.stats,
        crate::stats::Stats::of(player.level, &player.bag)
    );
}

/// 1레벨부터 쌓은 경험치.
fn progress_of(world: &World, id: u16) -> u32 {
    let save = world.save(id).unwrap();
    (1..save.level).map(exp_need).sum::<u32>() + save.exp
}

/// 아무 몬스터 근처의 캐릭터. `wild`면 말이 안 되는 값도 섞는다.
fn random_save(world: &World, rng: &mut Rng, round: usize, wild: bool) -> CharacterSave {
    let monsters = &world.monsters.all;
    let near = monsters[rng.below(monsters.len())].pos;
    let jitter = |at: u8, rng: &mut Rng| at.saturating_add(rng.below(5) as u8).saturating_sub(2);
    let pos = Pos::new(jitter(near.x, rng), jitter(near.y, rng));
    let weapon = |rng: &mut Rng| 1 + rng.below(usize::from(WEAPON_KINDS)) as u8;
    let mut save = CharacterSave {
        level: 1 + rng.below(20) as u8,
        pos: Some(pos),
        ..CharacterSave::new_guest(format!("p{}", round % 50), weapon(rng))
    };
    save.items.push(ItemStack {
        uid: 2,
        item: GameData::load().starter(weapon(rng)).id,
        plus: 0,
        slot: slot::SPARE,
    });
    save.next_uid = 3;
    if !wild {
        return save;
    }
    CharacterSave {
        level: rng.below(256) as u8,
        exp: rng.next() as u32,
        hp: rng.below(3) as u16 * 40,
        mp: rng.next() as u16,
        dir: rng.below(4) as u8,
        items: (0..rng.below(8))
            .map(|_| ItemStack {
                uid: rng.below(6) as u32,
                item: rng.below(70) as u8,
                plus: rng.below(15) as u8,
                slot: rng.below(7) as u8,
            })
            .collect(),
        next_uid: rng.below(6) as u32,
        focus: Focus {
            counts: std::array::from_fn(|_| rng.below(6) as u8),
            band: rng.below(600) as u16,
        },
        boons: Boons {
            slots: rng.below(10) as u8,
            speed: rng.below(4) as u8,
            ..Boons::default()
        },
        ..save
    }
}

fn nearby_target(world: &World, id: u16, rng: &mut Rng) -> u16 {
    let at = world.save(id).unwrap().pos.unwrap();
    let near: Vec<u16> = world.monsters.hittable(at, 6);
    match rng.below(10) {
        0 => rng.next() as u16,
        _ if near.is_empty() => 0,
        _ => world.monsters.all[usize::from(near[rng.below(near.len())])].id,
    }
}

/// 아무 요청. 말이 안 되는 것도 섞여 있다.
pub(super) fn random_request(rng: &mut Rng, target: u16) -> ClientMsg {
    let byte = |rng: &mut Rng| rng.next() as u8;
    match rng.below(20) {
        0..5 => ClientMsg::Step {
            seq: rng.next() as u16,
            dir: rng.below(5) as u8,
        },
        5..11 => ClientMsg::Attack { target },
        11..15 => ClientMsg::Skill {
            skill: 1 + rng.below(72) as u8,
            target,
        },
        15 => ClientMsg::Skill {
            skill: byte(rng),
            target,
        },
        16 => match rng.below(4) {
            0 => ClientMsg::Block {
                name: format!("p{}", rng.below(120)),
                on: rng.below(3) > 0,
            },
            1 => ClientMsg::Chat {
                text: "안녕".into(),
            },
            _ => ClientMsg::Swap { slot: slot::SPARE },
        },
        17 => ClientMsg::Buy {
            entry: byte(rng),
            count: byte(rng),
        },
        18 => ClientMsg::UsePotion { kind: byte(rng) },
        _ => {
            let uid = rng.below(5) as u32;
            match rng.below(6) {
                0 => ClientMsg::Unequip { uid },
                1 => ClientMsg::Sell { uid },
                2 => ClientMsg::Enhance { uid },
                _ => ClientMsg::Equip {
                    uid,
                    slot: rng.below(6) as u8,
                },
            }
        }
    }
}
