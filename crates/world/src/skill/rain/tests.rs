use protocol::dir::RIGHT;
use protocol::{ItemStack, ServerMsg, slot, status};

use super::*;
use crate::combat::boosted;
use crate::data::GameData;
use crate::data::skill::EffectKind::DefDown;
use crate::focus::Focus;
use crate::growth::exp_need;
use crate::player::CharacterSave;
use crate::status::Statuses;
use crate::world::testing::{Sim, effects, hits, veteran};

const FOX: u8 = 7;
const ORB: u8 = 8;
const RAIN: u8 = 80;
/// 유리 오브와 나무 카타나.
const GLASS_ORB: u8 = 43;
const WOODEN_KATANA: u8 = 7;

/// 오브를 들고 예비로 카타나를 낀, 필살기가 열린 사람.
fn caller(x: i16, y: i16) -> CharacterSave {
    let gear = [(GLASS_ORB, slot::MAIN), (WOODEN_KATANA, slot::SPARE)];
    let items = gear.iter().zip(1..).map(|(&(item, slot), uid)| ItemStack {
        uid,
        item,
        plus: 0,
        slot,
    });
    CharacterSave {
        items: items.collect(),
        next_uid: 3,
        ..veteran("가", ORB, 6, x, y)
    }
}

/// 비를 부를 사람과, 맞기만 하고 쓰러지지 않는 여우들.
fn sky(x: i16, y: i16, foxes: &[(i16, i16)]) -> (Sim, u16) {
    let foxes: Vec<_> = foxes.iter().map(|&(x, y)| (FOX, x, y)).collect();
    let mut sim = Sim::with_monsters(&foxes);
    sim.hold_monsters();
    for fox in &mut sim.world.monsters.all {
        fox.hp = 10_000_000;
    }
    let id = sim.join(caller(x, y));
    sim.advance_by(5);
    (sim, id)
}

/// 비를 부르고 그 틱에 받은 것을 돌려준다.
fn call(sim: &mut Sim, id: u16) -> Vec<ServerMsg> {
    sim.skill(id, RAIN, 0);
    let msgs = sim.tick(id);
    assert!(falling(&sim.player(id).statuses), "{msgs:?}");
    msgs
}

fn falling(statuses: &Statuses) -> bool {
    statuses.has(Rain)
}

/// `id`가 때린 (맞은 번호, 양). 모두 스킬로 때린 것이어야 한다.
fn drops(msgs: &[ServerMsg], id: u16) -> Vec<(u16, u32)> {
    let own = hits(msgs).into_iter().filter(|hit| hit.0 == id);
    own.map(|(_, dst, amount, kind, _)| {
        assert_eq!(kind, hit_kind::SKILL);
        (dst, amount)
    })
    .collect()
}

#[test]
fn it_falls_ten_times_a_second_apart_wherever_i_go_with_the_strength_it_began_with() {
    // 왼쪽 여우는 처음에만, 오른쪽 여우는 다섯 칸 걸은 뒤에만 화면에 들어온다.
    let (mut sim, id) = sky(60, 60, &[(30, 60), (62, 60), (95, 60)]);
    let [west, near, east] = [0, 1, 2].map(|slot| sim.monster(slot).id);
    let def = u32::from(GameData::load().monsters[usize::from(FOX) - 1].def);
    let blow = boosted(sim.player(id).stats.atk, 2.0 * 1.9) - def;

    let mut fell = Vec::new();
    for tick in 0..=130 {
        match tick {
            0 => sim.skill(id, RAIN, 0),
            // 무기를 바꾸고 약해져도 부른 순간의 힘 그대로다.
            5 => sim.swap(id),
            15 => sim.player(id).stats.atk = 1,
            21..=33 => sim.step(id, tick, RIGHT),
            _ => {}
        }
        let msgs = sim.tick(id);
        let casts = msgs
            .iter()
            .filter(|m| matches!(m, ServerMsg::SkillFx { .. }));
        assert_eq!(casts.count(), usize::from(tick == 0), "{tick}틱");
        let drops = drops(&msgs, id);
        assert!(drops.iter().all(|&(_, amount)| amount == blow));
        if !drops.is_empty() {
            fell.push((tick, drops.iter().map(|drop| drop.0).collect::<Vec<_>>()));
        }
    }
    assert!(sim.player(id).pos.x >= 65);
    assert_ne!(sim.player(id).bag.weapon().id, ORB);
    let times: Vec<u16> = fell.iter().map(|(tick, _)| *tick).collect();
    assert_eq!(times, [0, 10, 20, 30, 40, 50, 60, 70, 80, 90]);
    assert_eq!(fell[0].1, [west, near]);
    assert_eq!(fell[9].1, [near, east], "비도 나를 따라온다");
}

#[test]
fn a_weakness_is_gone_before_the_drop_of_the_tick_it_ends() {
    let (mut sim, id) = sky(60, 60, &[(62, 60)]);
    let def = u32::from(GameData::load().monsters[usize::from(FOX) - 1].def);
    let blow = boosted(sim.player(id).stats.atk, 2.0 * 1.9);
    call(&mut sim, id);
    let now = sim.world.tick;
    let fox = &mut sim.world.monsters.all[0];
    let weakness = Lasting::new(DefDown, 0.5, 0, id, now, 20);
    assert!(fox.statuses.put(weakness, fox.id, now).is_some());

    let fell: Vec<u32> = (1..=20)
        .flat_map(|_| drops(&sim.tick(id), id))
        .map(|(_, amount)| amount)
        .collect();
    assert_eq!(fell, [blow - def / 2, blow - def]);
}

#[test]
fn everyone_is_told_how_long_it_lasts() {
    let (mut sim, id) = sky(60, 60, &[(62, 60)]);
    let watcher = sim.join(veteran("나", ORB, 0, 61, 61));
    sim.advance_by(5);
    let whole = (id, status::RAIN, 0, 10_000, id);
    assert_eq!(effects(&call(&mut sim, id)), [whole]);
    assert_eq!(effects(sim.last(watcher)), [whole]);

    sim.advance_by(36);
    let late = sim.join(veteran("다", ORB, 0, 61, 62));
    let rest = (id, status::RAIN, 0, 6300, id);
    let seen = effects(&sim.tick(late));
    assert!(seen.contains(&rest), "늦게 보면 남은 시간을 안다: {seen:?}");

    // 때가 되어 그치는 것은 모두가 스스로 안다.
    for _ in 37..100 {
        assert!(falling(&sim.player(id).statuses));
        for who in [id, watcher] {
            assert!(effects(sim.last(who)).is_empty());
        }
        sim.advance();
    }
    assert!(!falling(&sim.player(id).statuses));
    assert!(effects(sim.last(id)).is_empty());
}

#[test]
fn it_stops_the_moment_i_enter_town_and_does_not_come_back() {
    // 마을은 x가 104부터다.
    let (mut sim, id) = sky(103, 120, &[(100, 120)]);
    let watcher = sim.join(veteran("나", ORB, 0, 102, 121));
    sim.advance_by(5);
    call(&mut sim, id);
    sim.advance_by(9);
    // 다음 때림과 같은 틱에 들어서면 그 때림부터 없다.
    sim.step(id, 1, RIGHT);
    let msgs = sim.tick(id);
    let over = (id, status::RAIN, 0, 0, 0);
    assert_eq!(effects(&msgs), [over]);
    assert_eq!(effects(sim.last(watcher)), [over]);
    assert!(drops(&msgs, id).is_empty());
    assert!(!falling(&sim.player(id).statuses));

    sim.step(id, 2, protocol::dir::LEFT);
    for _ in 0..100 {
        let msgs = sim.tick(id);
        assert!(drops(&msgs, id).is_empty() && effects(&msgs).is_empty());
    }
    assert_eq!(sim.player(id).pos.x, 103);
}

#[test]
fn it_stops_when_i_fall_or_leave() {
    let (mut sim, id) = sky(60, 60, &[(62, 60)]);
    call(&mut sim, id);
    sim.advance_by(5);
    let slot = sim.world.slot(id).unwrap();
    sim.player(id).hp = 1;
    sim.world.hurt_player(0, slot, 1000);
    assert!(sim.player(id).is_dead() && !falling(&sim.player(id).statuses));
    for _ in 0..100 {
        assert!(drops(&sim.tick(id), id).is_empty());
    }
    assert!(!sim.player(id).is_dead());

    let (mut sim, id) = sky(60, 60, &[(62, 60)]);
    let watcher = sim.join(veteran("나", ORB, 0, 61, 61));
    sim.advance_by(5);
    call(&mut sim, id);
    sim.advance_by(5);
    let save = sim.leave(id);
    let id = sim.join(save);
    for _ in 0..100 {
        sim.advance();
        assert!(hits(sim.last(watcher)).is_empty());
        assert!(!falling(&sim.player(id).statuses));
    }
}

#[test]
fn only_the_call_is_a_fight() {
    let (mut sim, id) = sky(60, 60, &[(62, 60)]);
    let mut save = sim.leave(id);
    (save.level, save.exp) = (9, 0);
    let id = sim.join(save);
    sim.advance();
    call(&mut sim, id);
    let band = |sim: &Sim| sim.world.save(id).unwrap().focus.band;
    assert_eq!(band(&sim), 1 << (ORB - 1));

    // 새 구간에 들어선 뒤에 떨어지는 것은 세지 않는다.
    let slot = sim.world.slot(id).unwrap();
    sim.world.reward(slot, exp_need(9), 0, false);
    assert_eq!(sim.player(id).level, 10);
    sim.advance_by(48);
    let katana = protocol::ClientMsg::Unequip { uid: 2 };
    assert!(sim.player(id).bag.has_spare(slot::SPARE));
    sim.ask(id, katana.clone());
    assert!(
        sim.player(id).bag.has_spare(slot::SPARE),
        "아직 싸우는 중이다"
    );
    sim.ask(id, katana);
    assert!(!sim.player(id).bag.has_spare(slot::SPARE));
    assert!(falling(&sim.player(id).statuses));
    sim.advance_by(60);
    let focus = Focus {
        counts: [6; 9],
        band: 0,
    };
    assert_eq!(sim.world.save(id).unwrap().focus, focus);
}
