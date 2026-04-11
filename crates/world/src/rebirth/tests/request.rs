//! 환생을 받아들이고 거절하는 것.

use protocol::dir::RIGHT;
use protocol::hit_kind;

use super::*;
use crate::data::skill::EffectKind::AtkUp;
use crate::focus::Focus;
use crate::status::Lasting;
use crate::world::testing::hits;

/// 카타나의 첫 스킬, 10레벨과 셋째 전념에 열리는 스킬.
const DRAW: u8 = 9;
const AT_LEVEL_TEN: u8 = 11;
const VOID: u8 = 16;

/// 무엇이든 조금씩 가진 30레벨. 카타나 전념은 셋이다.
fn rich() -> CharacterSave {
    let gear = [
        (12, 6, slot::MAIN),
        (47, 0, slot::SPARE),
        (55, 4, slot::ARMOR),
        (7, 9, slot::BAG),
        (60, 2, slot::BAG),
    ];
    CharacterSave {
        hp: 100,
        mp: 100,
        gold: 98_765,
        hp_potion: 12,
        mp_potion: 7,
        focus: Focus {
            counts: [0, 3, 0, 0, 0, 0, 0, 1, 0],
            band: 0,
        },
        blocked: vec!["나쁜말".into()],
        guest: false,
        ..elder(&gear, slots(1))
    }
}

#[test]
fn a_new_life_starts_at_one_and_keeps_everything_else() {
    let before = rich();
    let mut sim = Sim::new();
    let id = sim.join(before.clone());
    let watcher = sim.join_at("나", 130, 128);
    sim.advance_by(5);
    let now = sim.world.tick;
    // 걸린 효과와 돌고 있는 재사용 대기.
    let player = sim.player(id);
    (player.hp, player.mp) = (100, 100);
    let buff = Lasting::new(AtkUp, 0.5, 0, id, now, 100);
    player.statuses.put(buff, id, now);
    player.cooldowns.start(DRAW, now, now + 30);
    player.cooldowns.start(crate::combat::SWAP, now, now + 12);
    sim.world
        .handle(id, protocol::ClientMsg::UsePotion { kind: 0 });
    let hp = sim.player(id).hp;
    let waits = sim.player(id).cooldowns.left(now);
    assert_eq!(waits.len(), 3);

    sim.rebirth(id, boon::COOLDOWN, KATANA);
    let boons = Boons {
        slots: 1,
        ..chosen(KATANA, 1, 0)
    };
    let stats = crate::stats::Stats::of(1, &sim.player(id).bag, &boons);
    let after = sim.world.save(id).unwrap();
    assert_eq!(
        after,
        CharacterSave {
            level: 1,
            exp: 0,
            hp: stats.max_hp,
            mp: stats.max_mp,
            hp_potion: 11,
            items: vec![
                ItemStack {
                    slot: slot::BAG,
                    ..before.items[0].clone()
                },
                ItemStack {
                    slot: slot::BAG,
                    ..before.items[1].clone()
                },
                before.items[2].clone(),
                ItemStack {
                    slot: slot::MAIN,
                    ..before.items[3].clone()
                },
                before.items[4].clone(),
            ],
            boons,
            ..before
        }
    );
    assert!(sim.player(id).statuses.has(AtkUp));
    assert_eq!(
        sim.player(id).cooldowns.left(now),
        waits,
        "돌고 있던 대기는 줄지도 사라지지도 않는다"
    );

    let msgs = sim.tick(id);
    let reborn = ServerMsg::Reborn {
        id,
        rebirths: 2,
        step_ms: 300,
    };
    let healed = ServerMsg::Hit {
        src: id,
        dst: id,
        amount: stats.max_hp.saturating_sub(hp),
        kind: hit_kind::HEAL,
        hp_pct: 100,
    };
    let weapon = ServerMsg::Weapon {
        id,
        item: 7,
        plus: 9,
    };
    let potion = hits(&msgs)[0].4;
    assert!(potion < 100, "물약을 마신 것이 먼저다");
    assert_eq!((&msgs[1], &msgs[2]), (&reborn, &weapon), "{msgs:?}");
    assert_eq!(msgs[4], healed);
    assert!(
        matches!(
            &msgs[5..],
            [
                ServerMsg::Inventory { items },
                ServerMsg::Focus { counts, band: 0 },
                ServerMsg::Boons { slots: 1, speed: 0, cooldowns, .. },
                ServerMsg::Stats { level: 1, exp: 0, .. },
            ] if items == &after.items && counts[1] == 3 && cooldowns[1] == 1
        ),
        "{msgs:?}"
    );
    let seen = sim.last(watcher);
    assert_eq!((&seen[0], &seen[1]), (&reborn, &weapon));
    assert_eq!(seen.last(), Some(&healed), "은혜는 본인에게만 알린다");
}

#[test]
fn focus_still_opens_skills_and_makes_them_strong() {
    let mut sim = Sim::new();
    let id = sim.join(rich());
    sim.advance();
    let slot = sim.world.slot(id).unwrap();
    let scale = sim.world.effect_scale(slot);
    sim.rebirth(id, boon::SPEED, 0);
    sim.advance();
    assert_eq!(sim.world.effect_scale(slot), scale);
    sim.skill(id, AT_LEVEL_TEN, 0);
    assert_eq!(refusals(&sim.tick(id)), [reject::SKILL_LOCKED]);
    let msgs = sim.cast(id, VOID, 0);
    assert!(refusals(&msgs).is_empty());
}

#[test]
fn only_what_changed_is_told_but_the_bag_focus_and_boons_always_are() {
    let mut sim = Sim::new();
    let id = sim.join(elder(&[(7, 0, slot::MAIN)], Boons::default()));
    sim.advance();
    sim.rebirth(id, boon::SPEED, 0);
    let msgs = sim.tick(id);
    assert!(
        matches!(
            &msgs[..],
            [
                ServerMsg::Reborn {
                    rebirths: 1,
                    step_ms: 200,
                    ..
                },
                ServerMsg::Inventory { .. },
                ServerMsg::Focus { .. },
                ServerMsg::Boons { speed: 1, .. },
                ServerMsg::Stats { level: 1, .. },
            ]
        ),
        "{msgs:?}"
    );

    // 같은 무기라도 강화 수치가 다르면 겉모습이 달라진다.
    let gear = [(7, 2, slot::MAIN), (7, 10, slot::BAG)];
    let id = sim.join(CharacterSave {
        name: "나".into(),
        ..elder(&gear, Boons::default())
    });
    sim.advance();
    sim.rebirth(id, boon::SLOT, 0);
    let msgs = sim.tick(id);
    assert_eq!(sim.player(id).bag.hand().uid, 2);
    let weapon = ServerMsg::Weapon {
        id,
        item: 7,
        plus: 10,
    };
    assert!(msgs.contains(&weapon), "{msgs:?}");
}

#[test]
fn waiting_blows_are_dropped_but_waiting_steps_are_not() {
    let mut sim = Sim::new();
    let id = sim.join(rich());
    sim.advance();
    sim.skill(id, VOID, 0);
    sim.step(id, 1, RIGHT);
    sim.rebirth(id, boon::SPEED, 0);
    let msgs = sim.tick(id);
    let step = ServerMsg::StepAck {
        seq: 1,
        x: 129,
        y: 128,
        ok: true,
    };
    assert!(msgs.contains(&step));
    let cast = |msg: &ServerMsg| matches!(msg, ServerMsg::SkillFx { .. });
    assert!(!msgs.iter().any(cast) && refusals(&msgs).is_empty());
}

/// `save`로 들어온 사람의 요청이 `code`로 거절되고 아무것도 바뀌지 않는다.
fn refuses(save: CharacterSave, (boon, weapon): (u8, u8), code: u8) {
    let mut sim = Sim::new();
    let id = sim.join(save);
    sim.advance();
    let before = sim.world.save(id);
    let player = sim.player(id);
    player.cooldowns.start(DRAW, 0, 1000);
    let waits = player.cooldowns.left(0);
    sim.rebirth(id, boon, weapon);
    assert_eq!(sim.world.save(id), before, "은혜 {boon}, 무기 {weapon}");
    assert_eq!(sim.player(id).cooldowns.left(0), waits);
    assert_eq!(sim.tick(id), [ServerMsg::Reject { code }]);
}

/// 가방에 갑옷이 `count`개 든, 환생해도 아무것도 벗지 않는 사람.
fn stuffed(count: usize, boons: Boons) -> CharacterSave {
    let mut gear = vec![(55, 0, slot::BAG); count];
    gear.push((7, 0, slot::MAIN));
    elder(&gear, boons)
}

#[test]
fn each_refusal_comes_in_its_turn_and_changes_nothing() {
    let good = (boon::SPEED, 0);
    let full = Boons {
        slots: 7,
        speed: 4,
        ..chosen(KATANA, 180, 0)
    };
    let bad = [
        (0, 0),
        (5, 0),
        (255, 0),
        (boon::COOLDOWN, 0),
        (boon::COOLDOWN, 10),
        (boon::POWER, 0),
        (boon::POWER, 10),
        (boon::SLOT, 1),
        (boon::SPEED, 9),
    ];
    // 표의 아래쪽 이유까지 모두 겹쳐 두고 위에서부터 하나씩 없앤다.
    let outside = Some(Pos::new(103, 128));
    let crowded = stuffed(31, full);
    for (request, code) in [(good, 1), (bad[0], 1)] {
        let save = CharacterSave {
            level: 29,
            pos: outside,
            ..crowded.clone()
        };
        refuses(save, request, code);
    }
    let young = CharacterSave {
        level: 29,
        ..crowded.clone()
    };
    refuses(young, bad[0], reject::LEVEL_TOO_LOW);
    for request in bad {
        refuses(crowded.clone(), request, reject::NOT_FOUND);
    }
    for request in [(boon::SLOT, 0), good, (boon::COOLDOWN, KATANA)] {
        refuses(crowded.clone(), request, reject::MAX_BOON);
    }
    refuses(crowded, (boon::POWER, KATANA), reject::INVENTORY_FULL);
    let low = CharacterSave {
        level: 29,
        ..elder(&[(7, 0, slot::MAIN)], Boons::default())
    };
    refuses(low, good, reject::LEVEL_TOO_LOW);
}

#[test]
fn the_dead_get_no_answer() {
    let mut sim = Sim::new();
    let id = sim.join(rich());
    sim.advance();
    (sim.player(id).hp, sim.player(id).revive_at) = (0, Some(1000));
    sim.advance();
    let before = sim.world.save(id);
    sim.rebirth(id, boon::SPEED, 0);
    assert!(sim.tick(id).is_empty());
    assert_eq!(sim.world.save(id), before);
}

#[test]
fn a_bag_of_exactly_thirty_is_enough() {
    refuses(
        stuffed(31, Boons::default()),
        (boon::SPEED, 0),
        reject::INVENTORY_FULL,
    );
    let mut sim = Sim::new();
    let id = sim.join(stuffed(30, Boons::default()));
    sim.advance();
    sim.rebirth(id, boon::SPEED, 0);
    assert!(refusals(&sim.tick(id)).is_empty());
    assert_eq!(sim.player(id).level, 1);
}

#[test]
fn asking_twice_in_one_tick_works_once() {
    let mut sim = Sim::new();
    let id = sim.join(rich());
    sim.advance();
    for _ in 0..2 {
        sim.rebirth(id, boon::POWER, KATANA);
    }
    assert_eq!(refusals(&sim.tick(id)), [reject::LEVEL_TOO_LOW]);
    assert_eq!(sim.player(id).boons.powers[1], 1);
    assert_eq!(sim.player(id).boons.rebirths(), 2);
}

#[test]
fn a_new_life_is_seen_by_those_who_come_later_and_survives_leaving() {
    let mut sim = Sim::new();
    let id = sim.join(rich());
    sim.advance();
    sim.rebirth(id, boon::SPEED, 0);
    sim.advance();
    let save = sim.leave(id);
    let id = sim.join(save.clone());
    let msgs = sim.tick(id);
    assert!(msgs.contains(&save.boons.msg()), "접속하면 언제나 알린다");
    let late = sim.join_at("나", 129, 128);
    let msgs = sim.tick(late);
    let shown = msgs.iter().find_map(|msg| match *msg {
        ServerMsg::EnterPlayer {
            level,
            rebirths,
            step_ms,
            ..
        } => Some((level, rebirths, step_ms)),
        _ => None,
    });
    assert_eq!(shown, Some((1, 2, 200)));
}

#[test]
fn leaving_right_after_a_rebirth_tells_nobody_else() {
    let mut sim = Sim::new();
    let id = sim.join(rich());
    let watcher = sim.join_at("나", 129, 128);
    sim.advance_by(5);
    sim.rebirth(id, boon::SPEED, 0);
    assert_eq!(sim.leave(id).level, 1);
    // 자리를 물려받은 사람에게 남의 환생이 가지 않는다.
    let next = sim.join_at("다", 128, 129);
    let reborn = |msg: &ServerMsg| matches!(msg, ServerMsg::Reborn { .. });
    assert!(!sim.tick(next).iter().any(reborn));
    assert!(!sim.last(watcher).iter().any(reborn));
}
