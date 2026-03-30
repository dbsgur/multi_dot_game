use protocol::dir::RIGHT;
use protocol::player_flag;

use super::*;
use crate::growth::exp_need;
use crate::map::Pos;
use crate::player::CharacterSave;
use crate::world::testing::{KATANA, STAFF, Sim, hits, refusals};
use crate::zone::Zone;

const TIGER: u8 = 9;
/// 카타나의 첫 스킬.
const DRAW: u8 = 9;

/// 다음 틱에 몬스터 0에게 맞는다. 체력은 `hp`만 남아 있다.
fn about_to_be_hit(sim: &mut Sim, id: u16, hp: u32) {
    sim.player(id).hp = hp;
    let monster = &mut sim.world.monsters.all[0];
    monster.statuses.clear();
    monster.attack_at = 0;
    monster.mood = crate::monster::Mood::Chase;
}

fn arena(level: u8) -> (Sim, u16) {
    let mut sim = Sim::with_monsters(&[(TIGER, 30, 30)]);
    sim.hold_monsters();
    let id = sim.join_as("가", KATANA, level, 29, 30);
    sim.advance_by(5);
    (sim, id)
}

#[test]
fn a_monster_takes_attack_minus_defence() {
    let (mut sim, id) = arena(30);
    let (hp, def) = (sim.player(id).hp, sim.player(id).stats.def);
    about_to_be_hit(&mut sim, id, hp);
    let msgs = sim.tick(id);
    let damage = u32::from(sim.world.data.monsters[8].atk - def);
    let src = sim.monster(0).id;
    assert_eq!(sim.player(id).hp, hp - damage);
    let pct = sim.player(id).hp_pct();
    assert_eq!(hits(&msgs), [(src, id, damage, hit_kind::NORMAL, pct)]);

    sim.player(id).stats.def = 1000;
    about_to_be_hit(&mut sim, id, 10);
    assert_eq!(hits(&sim.tick(id))[0].2, 1, "아무리 단단해도 1은 아프다");
}

/// 바깥 땅의 몬스터는 아무리 단단해도 공격력의 4분의 1은 아프게 한다.
#[test]
fn a_quarter_of_an_outer_monster_gets_through_any_armor() {
    // 켈베로스는 공격력이 967이다.
    let cerberus = 40;
    let mut sim = Sim::with_monsters(&[(cerberus, 30, 290)]);
    sim.hold_monsters();
    let id = sim.join_as("가", KATANA, 30, 29, 290);
    sim.advance_by(5);
    let mut taken = |def: u16| {
        let player = sim.player(id);
        (player.stats.def, player.stats.max_hp) = (def, 10_000);
        about_to_be_hit(&mut sim, id, 10_000);
        hits(&sim.tick(id))[0].2
    };
    assert_eq!(
        [0, 300, 725, 726, 9000].map(&mut taken),
        [967, 667, 242, 242, 242]
    );
}

/// `ticks` 동안 회복한 (체력, 마력).
fn recovered(sim: &mut Sim, id: u16, ticks: u32) -> (u32, u16) {
    let before = (sim.player(id).hp, sim.player(id).mp);
    sim.advance_by(ticks);
    (sim.player(id).hp - before.0, sim.player(id).mp - before.1)
}

#[test]
fn rest_restores_two_percent_a_second_and_ten_in_town() {
    for (at, percent) in [(90, 2), (120, 10)] {
        let mut sim = Sim::new();
        let id = sim.join_as("가", KATANA, 20, at, at);
        sim.tick(id);
        (sim.player(id).hp, sim.player(id).mp) = (1, 0);
        let (max_hp, max_mp) = (sim.player(id).stats.max_hp, sim.player(id).stats.max_mp);
        assert_eq!(
            recovered(&mut sim, id, 50),
            (
                max_hp * percent * 5 / 100,
                max_mp * percent as u16 * 5 / 100
            )
        );
        sim.advance_by(600);
        assert_eq!((sim.player(id).hp, sim.player(id).mp), (max_hp, max_mp));
    }
}

#[test]
fn hp_waits_five_seconds_after_a_hit_but_mp_does_not() {
    let (mut sim, id) = arena(30);
    let hp = sim.player(id).hp;
    about_to_be_hit(&mut sim, id, hp);
    sim.player(id).mp = 0;
    sim.advance();
    sim.hold_monsters();
    let (hp, mp) = recovered(&mut sim, id, 49);
    assert_eq!(hp, 0);
    assert!(mp > 0);
    assert!(recovered(&mut sim, id, 10).0 > 0);

    // 나갔다 들어와도 기다리는 시간은 그대로다.
    about_to_be_hit(&mut sim, id, 100);
    sim.advance();
    sim.hold_monsters();
    let save = sim.leave(id);
    let id = sim.join(save);
    assert_eq!(recovered(&mut sim, id, 49).0, 0);
}

#[test]
fn others_see_recovery() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 90, 90);
    let watcher = sim.join_at("나", 95, 90);
    sim.advance_by(5);
    sim.player(id).hp = 1;
    sim.advance_by(700);
    assert_eq!(sim.player(id).hp_pct(), 100);
    assert_eq!(sim.clients[&watcher].others[&id].hp_pct, 100);
}

#[test]
fn death_costs_five_percent_and_ends_in_town_after_three_seconds() {
    let (mut sim, id) = arena(10);
    let watcher = sim.join_at("나", 29, 33);
    sim.advance_by(5);
    sim.player(id).exp = 1000;
    sim.step(id, 1, protocol::dir::UP);
    sim.step(id, 2, protocol::dir::UP);
    about_to_be_hit(&mut sim, id, 1);
    let msgs = sim.tick(id);
    assert!(msgs.contains(&ServerMsg::Death { id }));
    assert!(sim.last(watcher).contains(&ServerMsg::Death { id }));
    assert!(
        msgs.contains(&ServerMsg::StepAck {
            seq: 2,
            x: 29,
            y: 29,
            ok: false
        }),
        "줄 서 있던 걸음은 거절된다"
    );
    assert_eq!((sim.player(id).hp, sim.player(id).exp), (0, 950));
    assert_eq!(sim.player(id).level, 10);
    sim.hold_monsters();

    // 쓰러져 있는 동안에는 말만 할 수 있다.
    let target = sim.monster(0).id;
    sim.step(id, 3, RIGHT);
    sim.attack(id, target);
    sim.skill(id, DRAW, target);
    sim.skill(id, 200, target);
    sim.swap(id);
    sim.say(id, "살려 주세요");
    let msgs = sim.tick(id);
    assert!(
        matches!(
            msgs[..],
            [
                ServerMsg::StepAck {
                    seq: 3,
                    x: 29,
                    y: 29,
                    ok: false
                },
                ServerMsg::Chat { .. }
            ]
        ),
        "{msgs:?}"
    );

    // 나중에 온 사람도 쓰러져 있는 것을 안다.
    let late = sim.join_at("다", 29, 35);
    let flags = sim.tick(late).iter().find_map(|msg| match *msg {
        ServerMsg::EnterPlayer {
            id: who,
            flags,
            hp_pct: 0,
            ..
        } if who == id => Some(flags),
        _ => None,
    });
    assert_eq!(flags, Some(player_flag::DEAD));

    sim.advance_by(30 - 3);
    assert!(sim.player(id).is_dead());
    let msgs = sim.tick(id);
    let pos = sim.player(id).pos;
    assert!(zone_at(pos).is_safe());
    assert_eq!(
        msgs[0],
        ServerMsg::Teleport {
            id,
            x: pos.x,
            y: pos.y
        }
    );
    assert!(matches!(msgs[1], ServerMsg::Stats { .. }));
    let player = sim.player(id);
    assert_eq!(player.hp, player.stats.max_hp);
    assert_eq!(player.mp, player.stats.max_mp);
    assert!(
        !sim.sees(id).contains(&watcher),
        "새 자리에서 바로 다시 본다"
    );
    sim.advance_by(5);
    assert!(!sim.sees(watcher).contains(&id));
}

#[test]
fn death_drops_the_waiting_requests() {
    let (mut sim, id) = arena(30);
    let target = sim.monster(0).id;
    sim.attack(id, target);
    assert_eq!(hits(&sim.tick(id))[0].0, id);
    sim.advance_by(6);

    // 두 틱 뒤에 나갈 공격을 걸어 두고 죽는다.
    sim.attack(id, target);
    about_to_be_hit(&mut sim, id, 1);
    let msgs = sim.tick(id);
    assert!(refusals(&msgs).is_empty(), "공격이 기다리고 있다");
    assert!(msgs.contains(&ServerMsg::Death { id }));
    sim.hold_monsters();
    for _ in 0..5 {
        assert!(hits(&sim.tick(id)).is_empty());
    }
}

#[test]
fn one_walks_again_from_the_tick_after_waking() {
    let (mut sim, id) = arena(10);
    about_to_be_hit(&mut sim, id, 1);
    sim.advance();
    sim.hold_monsters();
    let woke = |msgs: Vec<ServerMsg>| {
        let mut msgs = msgs.into_iter();
        msgs.any(|msg| matches!(msg, ServerMsg::Teleport { .. }))
    };
    while !woke(sim.tick(id)) {}
    sim.step(id, 1, RIGHT);
    let msgs = sim.tick(id);
    let walked = |msg: &ServerMsg| matches!(msg, ServerMsg::StepAck { ok: true, .. });
    assert!(msgs.iter().any(walked), "{msgs:?}");
}

#[test]
fn leaving_while_dead_starts_over_in_town() {
    let (mut sim, id) = arena(10);
    about_to_be_hit(&mut sim, id, 1);
    sim.advance();
    let save = sim.leave(id);
    assert_eq!((save.hp, save.pos), (0, Some(Pos::new(29, 30))));
    let id = sim.join(CharacterSave { mp: 0, ..save });
    let player = sim.player(id);
    assert!(!player.is_dead());
    assert!(zone_at(player.pos).is_safe());
    assert_eq!(
        (player.hp, player.mp),
        (player.stats.max_hp, player.stats.max_mp)
    );
}

#[test]
fn leaving_while_dead_does_not_change_where_i_wake() {
    for (at, home) in [
        ((60, 60), "town"),
        ((390, -100), "east_town"),
        ((-300, 100), "west_town"),
        ((-449, 100), "town"),
    ] {
        let mut sim = Sim::new();
        let id = sim.join(CharacterSave {
            hp: 0,
            pos: Some(Pos::new(at.0, at.1)),
            ..CharacterSave::new_guest("가".into(), KATANA)
        });
        assert_eq!(Some(zone_at(sim.player(id).pos)), Zone::named(home));
    }
}

#[test]
fn the_wounded_stay_wounded_after_reconnecting() {
    let (mut sim, id) = arena(10);
    (sim.player(id).hp, sim.player(id).mp, sim.player(id).exp) = (7, 3, 500);
    let save = sim.leave(id);
    assert_eq!((save.hp, save.mp, save.exp), (7, 3, 500));
    let id = sim.join(save);
    let player = sim.player(id);
    assert_eq!((player.hp, player.mp, player.exp), (7, 3, 500));
}

#[test]
fn impossible_saves_are_brought_into_range() {
    let mut sim = Sim::new();
    let save = |level, exp| CharacterSave {
        level,
        exp,
        ..CharacterSave::new_guest("가".into(), STAFF)
    };
    for (level, exp, fixed) in [
        (0, 5, (1, 5)),
        (3, u32::MAX, (3, exp_need(3) - 1)),
        (200, 10, (30, 0)),
    ] {
        let id = sim.join(save(level, exp));
        let player = sim.player(id);
        assert_eq!((player.level, player.exp), fixed);
        assert_eq!(
            (player.hp, player.mp),
            (player.stats.max_hp, player.stats.max_mp)
        );
        sim.tick(id);
        sim.leave(id);
    }
    let rich = CharacterSave {
        hp_potion: 200,
        mp_potion: 255,
        gold: u32::MAX,
        items: Vec::new(),
        ..save(5, 0)
    };
    let id = sim.join(rich);
    let player = sim.player(id);
    assert_eq!((player.hp_potion, player.mp_potion), (99, 99));
    assert_eq!(player.gold, u32::MAX);
    assert_eq!(player.bag.hand().item, 1, "빈손이면 무기를 쥐여 준다");
}
