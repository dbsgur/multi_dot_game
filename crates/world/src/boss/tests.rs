mod battle;
mod crowd;
mod fuzz;
mod points;
mod prize;
mod rebirth;
mod skills;

use protocol::{channel, reject};

use super::*;
use crate::combat::Blow;
use crate::data::GameData;
use crate::map::{Map, Pos, TILES};
use crate::monster::{Monster, can_stand};
use crate::world::Config;
use crate::world::testing::{KATANA, STAFF, Sim, hits, refusals};
use crate::zone::{Zone, zone_at};

pub(crate) const IMUGI: u8 = 10;
const ALTAR: Pos = Pos { x: 228, y: 236 };
/// 제단에서 20칸. 참여로 치는 가장 먼 거리다.
const EDGE: (i16, i16) = (208, 236);
/// 보스가 사라지기까지.
const LIFETIME: u32 = 6000;
const INTERVAL: u32 = 18_000;

const APPEARED: &str = "잿빛 이무기가 나타났습니다 (20레벨 이상 추천)";
const LEAVES_SOON: &str = "잿빛 이무기가 1분 뒤 떠납니다";
const LEFT: &str = "잿빛 이무기가 떠났습니다";
const SLAIN: &str = "잿빛 이무기를 쓰러뜨렸습니다";

/// 보스가 막 나타난 풀밭. 보스는 덤비지 않지만 내려치기는 한다.
fn arena() -> Sim {
    let mut sim = Sim::new();
    summon(&mut sim);
    boss_mut(&mut sim).attack_at = u32::MAX;
    sim
}

/// 다음 틱에 보스를 부르고 그 틱을 지낸다.
fn summon(sim: &mut Sim) {
    let next = sim.world.tick + 1;
    sim.world.boss.comes_after(next);
    sim.advance();
    assert_eq!(boss(sim).pos, ALTAR);
}

fn boss(sim: &Sim) -> &Monster {
    sim.monster(usize::from(sim.world.boss.slot))
}

fn boss_mut(sim: &mut Sim) -> &mut Monster {
    let slot = usize::from(sim.world.boss.slot);
    &mut sim.world.monsters.all[slot]
}

fn slot_of(sim: &Sim, id: u16) -> u16 {
    sim.world.slot(id).unwrap()
}

/// 이 레벨의 사람들이 참여하고 있을 때의 최대 체력.
fn max_hp(levels: &[u8]) -> u32 {
    let rules = &GameData::load().boss;
    let extra = |&level: &u8| rules.hp_per_level_sq * u32::from(level).pow(2);
    rules.hp_base + levels.iter().map(extra).sum::<u32>()
}

/// 걷지 않고 자리를 옮긴다.
fn put(sim: &mut Sim, id: u16, x: i16, y: i16) {
    let (slot, to) = (slot_of(sim, id), Pos::new(x, y));
    let from = std::mem::replace(&mut sim.player(id).pos, to);
    sim.world.grid.relocate(slot, from, to);
    sim.clients.get_mut(&id).unwrap().pos = Some(to);
}

/// `id`가 방어력을 빼기 전 공격력 `power`로 보스를 때린다.
fn hit(sim: &mut Sim, id: u16, power: u32) {
    let (slot, target) = (slot_of(sim, id), sim.world.boss.slot);
    let blow = Blow {
        weapon: sim.player(id).bag.weapon().id,
        power,
        kind: hit_kind::NORMAL,
    };
    sim.world.hurt_monster(slot, target, blow);
}

/// `id`가 보스를 쓰러뜨린다.
fn slay(sim: &mut Sim, id: u16) {
    boss_mut(sim).hp = 1;
    hit(sim, id, 10_000);
    assert_eq!(boss(sim).hp, 0);
}

/// 보스가 `wanted`로 알린 말들. 이름이 비어 있어야 운영자의 공지와 가려진다.
fn notices(msgs: &[ServerMsg], wanted: u8) -> Vec<&str> {
    let texts = msgs.iter().filter_map(|msg| match msg {
        ServerMsg::Chat {
            channel,
            name,
            text,
            ..
        } if *channel == wanted => {
            assert_eq!(name, "");
            Some(text.as_str())
        }
        _ => None,
    });
    texts.collect()
}

/// 받은 `Boss`마다 (상태, 남은 초, 체력, 최대 체력).
fn told(msgs: &[ServerMsg]) -> Vec<(u8, u16, u32, u32)> {
    let boss = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Boss {
            state,
            next_in,
            hp,
            max_hp,
            ..
        } => Some((state, next_in, hp, max_hp)),
        _ => None,
    });
    boss.collect()
}

#[test]
fn comes_every_thirty_minutes_and_leaves_after_ten() {
    let mut sim = Sim::new();
    let near = sim.join_at("가", 246, 236);
    let far = sim.join_at("나", 20, 20);
    let mut news = Vec::new();
    let mut appeared = None;
    let mut left = Vec::new();
    for tick in 1..=2 * INTERVAL + 10 {
        let msgs = sim.tick(far);
        // 멀리 있는 사람에게도 알린다.
        for text in notices(&msgs, channel::NOTICE) {
            news.push((tick, text.to_owned()));
            if text == APPEARED {
                appeared = Some(tick);
            }
        }
        for msg in sim.last(near) {
            assert!(!matches!(msg, ServerMsg::Death { .. }));
            if let ServerMsg::Leave { ids } = msg {
                assert_eq!(ids.len(), 1);
                left.push(tick);
            }
        }
        let seen = sim.clients[&near].others.values();
        let shown = seen.filter(|seen| seen.monster == Some(IMUGI)).count();
        match appeared.map(|at| tick - at) {
            Some(5..LIFETIME) => assert_eq!(shown, 1, "{tick}"),
            Some(0..5) => {}
            _ => assert_eq!(shown, 0, "{tick}"),
        }
    }
    let gone = INTERVAL + LIFETIME;
    let expected = [
        (INTERVAL, APPEARED),
        (gone - 600, LEAVES_SOON),
        (gone, LEFT),
        (2 * INTERVAL, APPEARED),
    ];
    assert_eq!(news, expected.map(|(tick, text)| (tick, text.to_owned())));
    assert_eq!(left, [gone]);
}

#[test]
fn everyone_always_knows_when_it_comes_and_how_it_fares() {
    let mut sim = Sim::new();
    sim.world.boss.comes_after(1250);
    let id = sim.join_at("가", 20, 20);
    assert_eq!(told(&sim.tick(id)), [(boss_state::WAITING, 125, 0, 0)]);
    let mut waiting = Vec::new();
    while sim.world.boss.since.is_none() {
        let news = told(&sim.tick(id));
        waiting.extend(news.into_iter().map(|news| (sim.world.tick, news)));
    }
    let left = |seconds| (boss_state::WAITING, seconds, 0, 0);
    let alive = |seconds| (boss_state::ALIVE, seconds, 10_000, 10_000);
    assert_eq!(
        waiting,
        [(50, left(120)), (650, left(60)), (1250, alive(600))],
        "기다리는 동안은 60초마다"
    );
    // 살아 있는 동안은 떠날 때까지 남은 시간을 1초마다 알린다.
    for tick in 1..LIFETIME {
        let expected = match tick % 10 {
            0 => vec![alive(600 - (tick / 10) as u16)],
            _ => vec![],
        };
        assert_eq!(told(&sim.tick(id)), expected, "{tick}");
    }
    let next_in = ((INTERVAL - LIFETIME) / 10) as u16;
    assert_eq!(told(&sim.tick(id)), [left(next_in)]);

    summon(&mut sim);
    sim.advance_by(105);
    slay(&mut sim, id);
    let next_in = (INTERVAL - 105).div_ceil(10) as u16;
    assert_eq!(
        told(&sim.tick(id)),
        [left(next_in)],
        "바뀌면 바로 한 번 알린다"
    );

    // 중간에 들어온 사람도 바로 안다.
    summon(&mut sim);
    sim.advance_by(13);
    let late = sim.join_at("나", 20, 20);
    assert_eq!(told(&sim.tick(late)), [alive(599)]);
}

#[test]
fn everyone_hears_that_it_was_slain() {
    let mut sim = arena();
    let slayer = sim.join_at("가", 227, 236);
    let far = sim.join_at("나", 20, 20);
    sim.advance_by(LIFETIME - 700);
    slay(&mut sim, slayer);
    let mut news = Vec::new();
    for _ in 0..LIFETIME {
        let msgs = sim.tick(far);
        news.extend(
            notices(&msgs, channel::NOTICE)
                .iter()
                .map(|&s| s.to_owned()),
        );
    }
    assert_eq!(news, [SLAIN], "떠난다는 말은 하지 않는다");
}

#[test]
fn a_test_server_can_call_it_early() {
    let mut world = World::new(
        Config {
            max_players: 2,
            seed: 1,
            boss_first_ticks: Some(3),
        },
        Map::load(&vec![0; TILES]).unwrap(),
    );
    for tick in 1..=5 {
        world.tick(|_, _| {});
        assert_eq!(world.boss.since.is_some(), tick >= 3);
    }
    assert_eq!(world.boss.next_at, 3 + INTERVAL);
}

#[test]
fn the_next_visit_does_not_depend_on_how_fast_it_fell() {
    let mut sim = arena();
    let id = sim.join_at("가", 227, 236);
    let appeared = sim.world.tick;
    let target = boss(&sim).id;
    sim.advance_by(50);
    slay(&mut sim, id);
    assert!(sim.tick(id).contains(&ServerMsg::Death { id: target }));
    assert!(sim.world.monsters.find(target).is_none());
    sim.attack(id, target);
    assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND]);
    assert_eq!(sim.world.boss.next_at, appeared + INTERVAL);
}

#[test]
fn steps_aside_when_another_monster_stands_on_the_altar() {
    let mut sim = Sim::with_monsters(&[(9, ALTAR.x, ALTAR.y)]);
    sim.hold_monsters();
    let next = sim.world.tick + 1;
    sim.world.boss.comes_after(next);
    sim.advance();
    assert_eq!(boss(&sim).pos.distance(ALTAR), 1);
    crate::monster::tests::check_tiles(&sim.world);
}

#[test]
fn the_real_altar_is_ready_for_a_fight() {
    let bytes =
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin")).unwrap();
    let map = Map::load(&bytes).unwrap();
    let rules = &GameData::load().boss;
    assert_eq!(rules.altar(), ALTAR);
    assert!(map.reachable().contains(&ALTAR));
    let open = square(ALTAR, rules.roam_radius).filter(|&pos| can_stand(&map, pos));
    assert!(open.count() > 100, "움직일 자리가 있다");
    // 아래쪽은 다른 땅과 가까워 막혀 있다.
    let near = |radius| square(ALTAR, radius).filter(|&pos| map.is_walkable(pos));
    for pos in near(rules.slam_reach()) {
        assert!(crate::grid::in_sight(ALTAR, pos), "{pos:?}");
    }
    for pos in near(rules.aim_radius) {
        assert_eq!(Some(zone_at(pos)), Zone::named("advanced"), "{pos:?}");
    }
}

#[test]
fn is_seen_even_behind_a_crowd_of_monsters() {
    let crowd: Vec<_> = square(Pos::new(206, 236), 5)
        .map(|pos| (1, pos.x, pos.y))
        .collect();
    assert!(crowd.len() > 100);
    let mut sim = Sim::with_monsters(&crowd);
    sim.hold_monsters();
    summon(&mut sim);
    let id = sim.join_at("가", 206, 236);
    let target = boss(&sim).id;
    for _ in 0..10 {
        sim.advance();
        assert!(sim.sees(id).contains(&target));
        assert_eq!(sim.sees(id).len(), 64);
    }
}
