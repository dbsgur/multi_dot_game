use std::collections::HashMap;

use protocol::ItemStack;

use super::super::testing::{check_gear, is_ultimate, random_skill, veteran};
use super::*;
use crate::focus::Focus;
use crate::growth::{self, MAX_LEVEL, exp_need};
use crate::monster::Mood;
use crate::rebirth::Boons;
use crate::zone::zone_at;

/// 실제 맵에서 아무 요청이나 마구 보내도 지켜져야 하는 것들.
#[test]
fn random_requests_never_break_the_world() {
    let world = |seed| {
        let config = Config {
            max_players: 60,
            seed,
            boss_first_ticks: None,
        };
        World::new(config, real_map())
    };
    check_seen([(1, false), (2, true)].map(|(seed, churn)| fuzz(world(seed), seed, churn, 4000)));
}

/// 문 여덟 곳에 보스를 부르고 그 구역에 몬스터를 채워, 구역과 구역 사이를 넘나들며 싸우게 한다.
#[test]
fn random_requests_at_the_gates_never_break_the_world() {
    let gates = [
        (102, 0),
        (113, 255),
        (255, 119),
        (0, 134),
        (102, -145),
        (113, 400),
        (400, 119),
        (-145, 134),
    ];
    let plays = (10..).zip(gates).map(|(seed, (x, y))| {
        let (map, data) = (real_map(), GameData::moved_to(Pos::new(x, y)));
        let homes = spawn::place(&map, data, &mut Rng::new(seed));
        let mut world = World::with_monsters(60, map, data, homes, Rng::new(seed));
        world.boss.comes_after(20);
        fuzz(world, seed, true, 4000)
    });
    check_seen(plays);
}

fn real_map() -> Map {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin"));
    Map::load(&bytes.unwrap()).unwrap()
}

/// 판마다 본 수를 모두 더하면 드문 것도 보았어야 한다.
fn check_seen(plays: impl IntoIterator<Item = Seen>) {
    let plays: Vec<Seen> = plays.into_iter().collect();
    let sum = |count: fn(&Seen) -> usize| plays.iter().map(count).sum::<usize>();
    let kills = sum(|seen| seen.kills);
    let (deaths, rebirths) = (sum(|seen| seen.deaths), sum(|seen| seen.rebirths));
    assert!(
        kills > 50 && deaths > 10 && rebirths > 5,
        "잡음 {kills}, 죽음 {deaths}, 환생 {rebirths}"
    );
    let (ultimates, rains) = (sum(|seen| seen.ultimates), sum(|seen| seen.rains));
    assert!(
        ultimates > 30 && rains > 0,
        "필살기 {ultimates}, 그 가운데 독의 비 {rains}"
    );
}

/// 한 판에서 본 수.
#[derive(Default)]
struct Seen {
    kills: usize,
    deaths: usize,
    rebirths: usize,
    ultimates: usize,
    /// 필살기 가운데 독의 비.
    rains: usize,
}

fn fuzz(mut world: World, seed: u64, churn: bool, rounds: usize) -> Seen {
    let mut rng = Rng::new(seed);
    world.tick(|_, _| {});

    let mut ids: Vec<u16> = Vec::new();
    let mut progress: HashMap<u16, u64> = HashMap::new();
    let mut seen = Seen::default();
    for round in 0..rounds {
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
            if rng.below(3) == 0 {
                let weapon = world.player(world.slot(id).unwrap()).bag.weapon().id;
                let skill = random_skill(&mut rng, weapon);
                let target = nearby_target(&world, id, &mut rng);
                world.handle(id, ClientMsg::Skill { skill, target });
            }
        }

        let moods: Vec<Mood> = world.monsters.all.iter().map(|m| m.mood).collect();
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
                    ServerMsg::Death { id: dead } if dead == id => seen.deaths += 1,
                    ServerMsg::Reborn { id: reborn, .. } if reborn == id => seen.rebirths += 1,
                    ServerMsg::SkillFx { src, skill, .. } if src == id && is_ultimate(skill) => {
                        seen.ultimates += 1;
                        seen.rains += usize::from(skill == 80);
                    }
                    _ => {}
                }
            }
        });

        // 한 사람은 한 마리에 100%까지만 받는다. 바깥 땅의 몬스터는 그 전체가 더 많거나 적다.
        let tick = world.tick;
        // 보스는 잡은 사람의 레벨로 준다. 경험치가 쌓이는 가장 높은 레벨의 몫이 가장 크다.
        let boss = &world.data.boss;
        let boss_prize = f64::from(exp_need(MAX_LEVEL - 1)) * boss.reward_exp_ratio;
        let boss_prize = (boss_prize as u32).max(boss.reward_exp_min);
        // 되살아나는 데 걸리는 시간은 그때그때 다르다. 앞 틱과 달라졌으면 지금 쓰러진 것이다.
        let fallen = world.monsters.all.iter().zip(moods).zip(0..);
        let fallen = fallen.filter_map(|((monster, before), slot)| {
            let kind = &world.data.monsters[monster.kind];
            let dead = matches!(monster.mood, Mood::Dead { .. }) && monster.mood != before;
            let worth = match slot == world.boss.slot {
                true => boss_prize,
                false => (growth::exp_of(kind.level) * kind.reward.max(100)).div_ceil(100),
            };
            dead.then_some(worth)
        });
        let worth: Vec<u32> = fallen.collect();
        seen.kills += worth.len();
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
            let gained = told.get(&id).copied().unwrap_or(0);
            let expected = progress[&id] + u64::from(gained);
            let died_now = player.revive_at == Some(tick + 30);
            assert!(
                now == expected || (died_now && now < expected) || player.level == MAX_LEVEL,
                "{expected} {now}"
            );
            progress.insert(id, now);
        }
    }
    seen
}

#[test]
fn the_same_seed_and_requests_replay_exactly() {
    let play = || {
        let mut rng = Rng::new(3);
        let mut sim = Sim::with_monsters(&[(1, 90, 90), (4, 70, 70), (7, 30, 30), (5, 60, 60)]);
        let mut frames = Vec::new();
        for (i, (x, y)) in [(91, 90), (69, 70), (31, 30), (60, 61)].iter().enumerate() {
            let mut save = veteran(&format!("p{i}"), 2 * i as u8 + 2, 6, *x, *y);
            save.items.push(ItemStack {
                uid: 2,
                item: 1,
                plus: 0,
                slot: slot::SPARE,
            });
            save.next_uid = 3;
            sim.join(save);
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

/// 첫 삶의 1레벨부터 쌓은 경험치. 환생할 때마다 30레벨까지의 경험치를 한 번씩 더 쌓은 것이다.
fn progress_of(world: &World, id: u16) -> u64 {
    let save = world.save(id).unwrap();
    let up_to = |level: u8| {
        (1..level)
            .map(|level| u64::from(exp_need(level)))
            .sum::<u64>()
    };
    let Boons {
        slots,
        speed,
        cooldowns,
        powers,
    } = save.boons;
    // 알리는 횟수는 65,535에서 멈추므로 여기서는 은혜를 직접 더한다.
    let rebirths = u64::from(slots)
        + u64::from(speed)
        + cooldowns.map(u64::from).iter().sum::<u64>()
        + powers.map(u64::from).iter().sum::<u64>();
    rebirths * up_to(MAX_LEVEL) + up_to(save.level) + u64::from(save.exp)
}

/// 고를 수 있는 만큼 고른 은혜. 재사용은 필살기가 0초가 되는 데까지고, 가끔은 공격력이 아주 많다. 많이 환생할수록 몸이 단단해지므로
/// 셋에 둘은 몬스터에게 쓰러질 만큼만 고른다.
pub(super) fn random_boons(rng: &mut Rng) -> Boons {
    let (most_haste, most_power) = match rng.below(40) {
        0 => (181, 60_000),
        1..14 => (181, 4),
        _ => (1, 1),
    };
    Boons {
        slots: rng.below(8) as u8,
        speed: rng.below(5) as u8,
        cooldowns: std::array::from_fn(|_| rng.below(most_haste) as u8),
        powers: std::array::from_fn(|_| rng.below(most_power) as u16),
    }
}

/// 말이 안 되게 높은 강화도 섞는다.
const PLUSES: [u16; 15] = [
    0,
    0,
    1,
    2,
    3,
    5,
    8,
    10,
    10,
    11,
    60,
    300,
    999,
    1200,
    u16::MAX,
];

/// 아무 몬스터 근처의 캐릭터. 보스가 나와 있으면 절반은 그 곁이다. `wild`면 말이 안 되는 값도 섞는다.
fn random_save(world: &World, rng: &mut Rng, round: usize, wild: bool) -> CharacterSave {
    let monsters = &world.monsters.all;
    let boss = &monsters[usize::from(world.boss.slot)];
    let most = [50, 5000][rng.below(2)];
    let any = |rng: &mut Rng| monsters[rng.below(monsters.len())].pos;
    let near = match boss.can_be_hurt() && rng.below(2) == 0 {
        true => boss.pos,
        // 수로는 바깥 땅의 몬스터가 훨씬 많다. 셋에 둘은 가운데 땅에서 시작해 본다.
        false => match rng.below(3) {
            0 => any(rng),
            _ => (0..50)
                .map(|_| any(rng))
                .find(|&pos| zone_at(pos).outer().is_none())
                .unwrap_or_else(|| any(rng)),
        },
    };
    let jitter = |at: i16, rng: &mut Rng| at - 2 + rng.below(5) as i16;
    let pos = Pos::new(jitter(near.x, rng), jitter(near.y, rng));
    let weapon = |rng: &mut Rng| 1 + rng.below(usize::from(WEAPON_KINDS)) as u8;
    let mut save = CharacterSave {
        level: match rng.below(2) {
            0 => MAX_LEVEL,
            _ => 1 + rng.below(20) as u8,
        },
        // 절반은 다친 채 들어와 쓰러지고, 마을에서 다시 시작해 환생도 한다.
        hp: 1 + rng.below(most) as u32,
        pos: Some(pos),
        focus: Focus {
            counts: [6; 9],
            band: 0,
        },
        // 절반은 필살기를 기다리지 않고 쓴다. 대신 많이 환생한 몸이라 좀처럼 쓰러지지 않는다.
        boons: Boons {
            cooldowns: [[180, 0][rng.below(2)]; 9],
            ..Boons::default()
        },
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
        hp: rng.below(3) as u32 * 40,
        mp: rng.next() as u16,
        dir: rng.below(4) as u8,
        items: (0..rng.below(8))
            .map(|_| ItemStack {
                uid: rng.below(6) as u32,
                item: rng.below(180) as u8,
                plus: PLUSES[rng.below(PLUSES.len())],
                slot: rng.below(14) as u8,
            })
            .collect(),
        next_uid: rng.below(6) as u32,
        focus: Focus {
            counts: std::array::from_fn(|_| rng.below(8) as u8),
            band: rng.below(600) as u16,
        },
        boons: Boons {
            slots: rng.below(10) as u8,
            speed: rng.below(6) as u8,
            ..random_boons(rng)
        },
        visited: rng.next() as u8,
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
    match rng.below(21) {
        0..5 => ClientMsg::Step {
            seq: rng.next() as u16,
            dir: rng.below(5) as u8,
        },
        5..11 => ClientMsg::Attack { target },
        11..15 => ClientMsg::Skill {
            skill: 1 + rng.below(90) as u8,
            target,
        },
        15 => ClientMsg::Skill {
            skill: byte(rng),
            target,
        },
        16 => match rng.below(5) {
            0 => ClientMsg::Block {
                name: format!("p{}", rng.below(120)),
                on: rng.below(3) > 0,
            },
            1 => ClientMsg::Chat {
                text: "안녕".into(),
            },
            2 => ClientMsg::Travel {
                zone: rng.below(23) as u8,
            },
            _ => ClientMsg::Swap {
                slot: rng.below(13) as u8,
            },
        },
        17 => ClientMsg::Buy {
            entry: byte(rng),
            count: byte(rng),
        },
        18 => ClientMsg::UsePotion { kind: byte(rng) },
        // 환생은 어디서나 되고 처음 마을로 옮겨지니, 싸움터를 비우지 않을 만큼만 청한다.
        19 => match rng.below(4) {
            0 => ClientMsg::Rebirth {
                boon: rng.below(6) as u8,
                weapon: rng.below(11) as u8,
            },
            _ => ClientMsg::Attack { target },
        },
        _ => {
            let uid = rng.below(5) as u32;
            match rng.below(6) {
                0 => ClientMsg::Unequip { uid },
                1 => ClientMsg::Sell { uid },
                2 => ClientMsg::Enhance { uid },
                _ => ClientMsg::Equip {
                    uid,
                    slot: rng.below(13) as u8,
                },
            }
        }
    }
}
