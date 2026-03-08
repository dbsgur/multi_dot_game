//! 여러 삶에 걸쳐, 여러 무기에 함께 쌓는 전념.

use protocol::focus_band::{BROKEN, NONE};

use super::*;
use crate::focus::{Focus, FocusTrack};
use crate::growth::exp_need;

const FOX: u8 = 7;

/// 한 삶의 세 구간에 `bands`의 무기들로 차례로 싸운다. 함께 전념할 수 있는 것은 `most`종류다.
fn live(track: &mut FocusTrack, bands: [&[u8]; 3], most: u32) {
    track.start_over();
    for level in 1..30u8 {
        let band = match level {
            1..5 => &[][..],
            5..10 => bands[0],
            10..20 => bands[1],
            _ => bands[2],
        };
        let now = u32::from(level) * 100;
        for &weapon in band {
            track.fought(weapon, level, now + 50, most);
        }
        track.level_up(level + 1, now + 99);
    }
}

fn newborn() -> FocusTrack {
    FocusTrack::restore(Focus::default(), 1, &Boons::default())
}

fn counts(track: &FocusTrack) -> [u8; 9] {
    assert_eq!(track.saved().band, NONE, "30레벨에는 구간이 없다");
    track.saved().counts
}

#[test]
fn focus_goes_on_from_the_last_life_until_six() {
    let mut track = newborn();
    let katana = [&[KATANA][..]; 3];
    let mut grown = Vec::new();
    for _ in 0..3 {
        live(&mut track, katana, 1);
        grown.push(counts(&track)[1]);
    }
    assert_eq!(grown, [3, 6, 6]);
    // 이미 여섯인 무기도 싸운 종류로 똑같이 센다.
    live(&mut track, [&[KATANA, BOW], &[BOW], &[BOW, KATANA]], 1);
    assert_eq!(counts(&track), [0, 6, 0, 0, 0, 0, 1, 0, 0]);
}

#[test]
fn the_first_band_of_a_second_life_adds_a_fourth() {
    let mut track = newborn();
    live(&mut track, [&[KATANA]; 3], 1);
    live(&mut track, [&[KATANA], &[], &[]], 1);
    assert_eq!(counts(&track)[1], 4);
}

#[test]
fn what_one_life_missed_the_next_can_fill() {
    let mut track = newborn();
    live(&mut track, [&[KATANA], &[KATANA, BOW], &[KATANA]], 1);
    assert_eq!(counts(&track)[1], 2);
    live(&mut track, [&[KATANA]; 3], 1);
    assert_eq!(counts(&track)[1], 5);
    live(&mut track, [&[KATANA], &[ORB], &[ORB]], 1);
    assert_eq!(counts(&track), [0, 6, 0, 0, 0, 0, 0, 2, 0]);
}

#[test]
fn a_slot_lets_one_more_weapon_grow_along() {
    let mut track = newborn();
    live(&mut track, [&[KATANA, ORB, KATANA], &[ORB], &[]], 2);
    assert_eq!(counts(&track), [0, 1, 0, 0, 0, 0, 0, 2, 0]);
    live(
        &mut track,
        [&[KATANA, ORB, BOW, KATANA], &[BOW, ORB], &[]],
        2,
    );
    assert_eq!(
        counts(&track),
        [0, 1, 0, 0, 0, 0, 1, 3, 0],
        "셋째로 싸우면 그 구간은 모두 끝난다"
    );
}

#[test]
fn seven_slots_carry_eight_weapons_but_never_nine() {
    let eight: Vec<u8> = (1..=8).collect();
    let nine: Vec<u8> = (1..=9).rev().collect();
    let mut track = newborn();
    live(&mut track, [&eight, &nine, &eight], 8);
    assert_eq!(counts(&track), [2, 2, 2, 2, 2, 2, 2, 2, 0]);
}

/// 여우 옆에 선 9레벨. 손에 카타나, 예비에 오브, 추가 칸에 활을 끼고 있다.
fn trio() -> (Sim, u16) {
    let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
    sim.hold_monsters();
    sim.world.monsters.all[0].hp = 100_000;
    let gear = [
        (7, 0, slot::MAIN),
        (43, 0, slot::SPARE),
        (37, 0, slot::EXTRA),
    ];
    let id = sim.join(CharacterSave {
        level: 9,
        pos: Some(Pos::new(90, 90)),
        ..elder(&gear, slots(1))
    });
    sim.advance_by(2);
    (sim, id)
}

fn strike(sim: &mut Sim, id: u16) -> u16 {
    let fox = sim.monster(0).id;
    sim.attack(id, fox);
    sim.advance_by(15);
    sim.world.save(id).unwrap().focus.band
}

fn grow_up(sim: &mut Sim, id: u16) -> Focus {
    let slot = sim.world.slot(id).unwrap();
    sim.world.reward(slot, exp_need(9), 0, false);
    sim.advance();
    assert_eq!(sim.player(id).level, 10);
    sim.world.save(id).unwrap().focus
}

#[test]
fn two_weapons_grow_together_even_after_reconnecting() {
    let (mut sim, id) = trio();
    assert_eq!(strike(&mut sim, id), 2);
    sim.swap_to(id, slot::SPARE);
    assert_eq!(strike(&mut sim, id), 130);
    let save = sim.leave(id);
    let id = sim.join(save);
    let msgs = sim.tick(id);
    assert!(
        msgs.iter()
            .any(|msg| matches!(msg, ServerMsg::Focus { band: 130, .. }))
    );
    assert_eq!(strike(&mut sim, id), 130);
    let grown = Focus {
        counts: [0, 1, 0, 0, 0, 0, 0, 1, 0],
        band: NONE,
    };
    assert_eq!(grow_up(&mut sim, id), grown);
}

#[test]
fn a_third_weapon_ends_it_for_all() {
    let (mut sim, id) = trio();
    strike(&mut sim, id);
    // 무기를 돌리므로 이제 2번 칸에는 활, 5번 칸에는 카타나가 있다.
    sim.swap(id);
    strike(&mut sim, id);
    sim.swap(id);
    assert_eq!(sim.player(id).bag.weapon().id, BOW);
    assert_eq!(strike(&mut sim, id), BROKEN);
    let save = sim.leave(id);
    let id = sim.join(save);
    assert_eq!(grow_up(&mut sim, id), Focus::default());
}
