use protocol::{ItemStack, look, reject, slot};

use super::*;
use crate::focus::Focus;
use crate::look::Look;
use crate::map::Pos;
use crate::world::testing::{Sim, refusals};

#[test]
fn a_new_guest_holds_the_chosen_weapon_and_five_potions() {
    for weapon in 1..=9 {
        let save = CharacterSave::new_guest("가".into(), weapon);
        let mut sim = Sim::new();
        let id = sim.join(save.clone());
        let player = sim.player(id);
        assert_eq!(player.bag.weapon().id, weapon);
        assert_eq!((player.hp_potion, player.mp_potion, player.gold), (5, 0, 0));
        let same = CharacterSave {
            hp: player.hp,
            mp: player.mp,
            pos: Some(player.pos),
            ..save
        };
        assert_eq!(
            sim.world.save(id),
            Some(same),
            "들어온 것만으로 바뀌지 않는다"
        );
    }
}

#[test]
fn everything_saved_comes_back_unchanged() {
    let stack = |uid, item, plus, slot| ItemStack {
        uid,
        item,
        plus,
        slot,
    };
    let save = CharacterSave {
        name: "가".into(),
        level: 22,
        exp: 1234,
        hp: 77,
        mp: 33,
        guest: false,
        admin: true,
        pos: Some(Pos::new(90, 91)),
        dir: protocol::dir::LEFT,
        gold: 98_765,
        hp_potion: 12,
        mp_potion: 7,
        items: vec![
            stack(4, 12, 7, slot::MAIN),
            stack(9, 47, 0, slot::SPARE),
            stack(2, 58, 1, slot::ARMOR),
            stack(11, 63, 0, slot::ACCESSORY),
            stack(12, 1, 0, slot::BAG),
        ],
        next_uid: 40,
        focus: Focus {
            counts: [0, 2, 0, 0, 0, 0, 0, 0, 0],
            band: protocol::focus_band::BROKEN,
        },
        blocked: vec!["나쁜말".into(), "Spammer".into()],
        visited: 0b101,
        boons: Boons {
            slots: 7,
            speed: 2,
            cooldowns: [0, 3, 0, 0, 0, 0, 0, 0, 255],
            powers: [0, 300, 0, 0, 0, 0, 0, 0, 65_535],
        },
        look: Look::parse(look::RACE.put(2) | look::SEX.put(1)).unwrap(),
    };
    let mut sim = Sim::new();
    let id = sim.join(save.clone());
    assert_eq!(sim.world.save(id).as_ref(), Some(&save));
    assert_eq!(sim.leave(id), save);
}

#[test]
fn boons_beyond_their_end_are_cut_when_joining() {
    let mut sim = Sim::new();
    let mut save = CharacterSave::new_guest("가".into(), 1);
    save.boons = Boons {
        slots: 8,
        speed: 9,
        cooldowns: [255; 9],
        powers: [65_535; 9],
    };
    let id = sim.join(save.clone());
    let cut = Boons {
        slots: 7,
        speed: 4,
        ..save.boons
    };
    assert_eq!(sim.world.save(id).unwrap().boons, cut);
}

#[test]
fn more_slots_and_focus_than_the_boons_allow_are_put_right() {
    let stacks = [slot::MAIN, slot::EXTRA, slot::EXTRA + 1].into_iter();
    let items: Vec<_> = stacks
        .zip(1..)
        .map(|(slot, uid)| ItemStack {
            uid,
            item: 7,
            plus: 0,
            slot,
        })
        .collect();
    let mut sim = Sim::new();
    for (slots, left, band) in [
        (0, [slot::MAIN, slot::BAG, slot::BAG], 511),
        (1, [slot::MAIN, slot::EXTRA, slot::BAG], 130),
        (2, [slot::MAIN, slot::EXTRA, slot::EXTRA + 1], 130),
    ] {
        let id = sim.join(CharacterSave {
            level: 12,
            items: items.clone(),
            next_uid: 4,
            focus: Focus {
                counts: [7; 9],
                band: 130,
            },
            boons: Boons {
                slots,
                ..Boons::default()
            },
            ..CharacterSave::new_guest("가".into(), 2)
        });
        let save = sim.leave(id);
        let worn: Vec<u8> = save.items.iter().map(|stack| stack.slot).collect();
        assert_eq!(worn, left, "무기 칸 {slots}번");
        let focus = Focus {
            counts: [6; 9],
            band,
        };
        assert_eq!(save.focus, focus);
    }
}

#[test]
fn the_first_frame_greets_in_the_agreed_order() {
    let mut sim = Sim::new();
    let save = CharacterSave {
        items: vec![
            ItemStack {
                uid: 1,
                item: 1,
                plus: 0,
                slot: slot::MAIN,
            },
            ItemStack {
                uid: 2,
                item: 7,
                plus: 0,
                slot: slot::SPARE,
            },
        ],
        blocked: vec!["나".into()],
        ..CharacterSave::new_guest("가".into(), 1)
    };
    let id = sim.join(save);
    sim.advance();
    sim.swap(id);
    sim.advance();
    let save = sim.leave(id);
    let id = sim.join(save);
    let msgs = sim.tick(id);
    assert!(
        matches!(
            &msgs[..],
            [
                ServerMsg::Welcome { .. },
                ServerMsg::Stats { .. },
                ServerMsg::Inventory { .. },
                ServerMsg::Focus { .. },
                ServerMsg::Boons { .. },
                ServerMsg::Blocked { names },
                ServerMsg::Visited { zones: 1 },
                ServerMsg::Cooldown {
                    skill: 0,
                    ms: 1400
                },
                ServerMsg::Boss { .. },
            ] if names == &["나"]
        ),
        "{msgs:?}"
    );
}

#[test]
fn people_are_found_by_name_whatever_the_case() {
    let mut sim = Sim::new();
    let id = sim.join_at("Tiger", 90, 90);
    assert_eq!(sim.world.find("tIGER"), Some(id));
    assert_eq!(sim.world.find("Tige"), None);
    assert_eq!(sim.world.name(id), Some("Tiger"));
    sim.leave(id);
    assert_eq!(sim.world.find("Tiger"), None);
    assert_eq!(sim.world.name(id), None);
}

#[test]
fn signing_up_and_becoming_an_operator_are_saved() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 90, 90);
    sim.world.set_guest(id, false);
    sim.world.set_admin(id, true);
    let watcher = sim.join_at("나", 91, 90);
    let msgs = sim.tick(watcher);
    let flags = msgs.iter().find_map(|msg| match msg {
        ServerMsg::EnterPlayer { flags, .. } => Some(*flags),
        _ => None,
    });
    assert_eq!(flags, Some(protocol::player_flag::ADMIN));
    let save = sim.leave(id);
    assert!(!save.guest && save.admin);
    // 이미 나간 번호는 조용히 무시한다.
    sim.world.set_guest(id, true);
    sim.world.set_admin(id, false);
}

#[test]
fn a_cooldown_of_three_minutes_outlasts_leaving() {
    const RAIN: u8 = 80;
    const THREE_MINUTES: u32 = 1800;
    let mut sim = Sim::new();
    let id = sim.join_at("가", 90, 90);
    // 오래전에 나간 사람을 잊는 틱에 나가면 가장 일찍 잊힌다.
    sim.advance_by(REMEMBER_TICKS);
    let now = sim.world.tick;
    let cooldowns = &mut sim.player(id).cooldowns;
    cooldowns.start(RAIN, now, now + THREE_MINUTES);
    let save = sim.leave(id);
    sim.advance_by(THREE_MINUTES - 10);
    let id = sim.join(save);
    let left = ServerMsg::Cooldown {
        skill: RAIN,
        ms: 900,
    };
    assert!(sim.tick(id).contains(&left));
}

#[test]
fn a_reused_name_does_not_wait_for_what_the_last_owner_did() {
    let mut sim = Sim::new();
    let speak = |sim: &mut Sim, id| {
        for _ in 0..5 {
            sim.say(id, "안녕");
        }
        refusals(&sim.tick(id))
    };
    let id = sim.join_at("Tiger", 100, 100);
    assert!(speak(&mut sim, id).is_empty());
    let save = sim.leave(id);
    let id = sim.join(save);
    assert_eq!(
        speak(&mut sim, id),
        [reject::CHAT_LIMIT; 5],
        "본인은 이어진다"
    );
    sim.leave(id);
    sim.world.forget_withdrawn("tiger");
    assert!(sim.world.names.remembers_nobody());
    let id = sim.join_at("Tiger", 100, 100);
    assert!(speak(&mut sim, id).is_empty());
}
