use protocol::look::{RACE, SEX};

use super::*;
use crate::player::CharacterSave;
use crate::world::testing::{Sim, refusals};

const ELF: u32 = RACE.put(1);
const ORC_WOMAN: u32 = RACE.put(2) | SEX.put(1);

/// `msgs`에 든 겉모습 알림마다 (번호, 겉모습).
fn looks(msgs: &[ServerMsg]) -> Vec<(u16, u32)> {
    let looks = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Look { id, look } => Some((id, look)),
        _ => None,
    });
    looks.collect()
}

fn dressed(name: &str, look: u32, x: i16, y: i16) -> CharacterSave {
    CharacterSave {
        pos: Some(crate::map::Pos::new(x, y)),
        look: Look::parse(look).unwrap(),
        ..CharacterSave::new_guest(name.into(), 1)
    }
}

#[test]
fn only_what_the_lists_offer_is_a_look() {
    assert_eq!(Look::parse(0), Some(Look::default()));
    assert_eq!(Look::parse(ORC_WOMAN).map(Look::bits), Some(ORC_WOMAN));
    // 인종은 셋뿐이고, 어느 부분에도 들지 않는 비트는 비어 있어야 한다.
    assert_eq!(Look::parse(RACE.put(3)), None);
    assert_eq!(Look::parse(1 << 18), None);
    assert_eq!(Look::parse(u32::MAX), None);
}

#[test]
fn the_look_is_told_on_entering_and_kept_when_leaving() {
    let mut sim = Sim::new();
    let me = sim.join(dressed("가", ORC_WOMAN, 60, 60));
    let other = sim.join(dressed("나", ELF, 61, 60));
    let msgs = sim.tick(me);
    let mine = msgs.iter().find_map(|msg| match msg {
        ServerMsg::Welcome { look, .. } => Some(*look),
        _ => None,
    });
    assert_eq!(mine, Some(ORC_WOMAN));
    let theirs = msgs.iter().find_map(|msg| match msg {
        ServerMsg::EnterPlayer { id, look, .. } if *id == other => Some(*look),
        _ => None,
    });
    assert_eq!(theirs, Some(ELF));
    assert_eq!(sim.leave(me).look.bits(), ORC_WOMAN);
}

#[test]
fn a_new_look_is_shown_to_me_and_to_those_who_see_me() {
    let mut sim = Sim::new();
    let me = sim.join_at("가", 60, 60);
    let near = sim.join_at("나", 62, 60);
    let far = sim.join_at("다", 160, 160);
    sim.advance();

    sim.look(me, ORC_WOMAN);
    sim.advance();
    assert_eq!(looks(sim.last(me)), [(me, ORC_WOMAN)]);
    assert_eq!(looks(sim.last(near)), [(me, ORC_WOMAN)]);
    assert_eq!(looks(sim.last(far)), []);
    assert_eq!(sim.player(me).look.bits(), ORC_WOMAN);

    assert_eq!(sim.clients[&near].others[&me].life.look, ORC_WOMAN);
}

#[test]
fn the_same_look_again_does_nothing() {
    let mut sim = Sim::new();
    let me = sim.join(dressed("가", ELF, 60, 60));
    sim.advance();
    sim.look(me, ELF);
    let msgs = sim.tick(me);
    assert_eq!((looks(&msgs), refusals(&msgs)), (vec![], vec![]));
    // 바꾼 것이 아니라서 바로 다음에 바꿔도 된다.
    sim.look(me, ORC_WOMAN);
    assert_eq!(looks(&sim.tick(me)), [(me, ORC_WOMAN)]);
}

#[test]
fn a_look_nobody_can_have_is_refused() {
    let mut sim = Sim::new();
    let me = sim.join_at("가", 60, 60);
    sim.advance();
    for unknown in [RACE.put(3), 1 << 18, u32::MAX] {
        sim.look(me, unknown);
        let msgs = sim.tick(me);
        assert_eq!(refusals(&msgs), [reject::NOT_FOUND], "{unknown:#x}");
        assert_eq!(looks(&msgs), []);
    }
    assert_eq!(sim.player(me).look, Look::default());
}

#[test]
fn it_changes_once_a_second_at_most() {
    let mut sim = Sim::new();
    let me = sim.join_at("가", 60, 60);
    sim.advance();
    sim.look(me, ELF);
    assert_eq!(looks(&sim.tick(me)), [(me, ELF)]);
    // 알린 지 9틱 뒤에 듣는 답까지는 거절이다.
    for _ in 0..9 {
        sim.look(me, ORC_WOMAN);
        let msgs = sim.tick(me);
        assert_eq!(refusals(&msgs), [reject::COOLDOWN]);
        assert_eq!(looks(&msgs), []);
    }
    sim.look(me, ORC_WOMAN);
    assert_eq!(looks(&sim.tick(me)), [(me, ORC_WOMAN)]);
}

#[test]
fn it_changes_anywhere_but_not_while_fallen() {
    let mut sim = Sim::new();
    // 마을 밖이다.
    let me = sim.join_at("가", 160, 160);
    sim.advance();
    sim.look(me, ELF);
    assert_eq!(looks(&sim.tick(me)), [(me, ELF)]);

    sim.advance_by(20);
    sim.player(me).revive_at = Some(u32::MAX);
    sim.look(me, ORC_WOMAN);
    let msgs = sim.tick(me);
    assert_eq!((looks(&msgs), refusals(&msgs)), (vec![], vec![]));
    assert_eq!(sim.player(me).look.bits(), ELF);
}
