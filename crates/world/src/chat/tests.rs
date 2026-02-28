use super::*;
use crate::player::CharacterSave;
use crate::world::testing::{Sim, refusals};

/// (말한 사람, 내용)
fn heard(sim: &mut Sim, id: u16) -> Vec<(u16, String)> {
    sim.tick(id)
        .into_iter()
        .filter_map(|msg| match msg {
            ServerMsg::Chat { id, text, .. } => Some((id, text)),
            _ => None,
        })
        .collect()
}

#[test]
fn only_people_who_see_the_speaker_hear_it() {
    let mut sim = Sim::new();
    let speaker = sim.join_at("가", 100, 100);
    let near = sim.join_at("나", 110, 100);
    let far = sim.join_at("다", 200, 200);
    for _ in 0..5 {
        sim.advance();
    }
    sim.clear();

    sim.say(speaker, "안녕");
    assert_eq!(heard(&mut sim, speaker), [(speaker, "안녕".to_owned())]);
    assert_eq!(sim.last(near).len(), 1);
    assert!(sim.last(far).is_empty());
}

#[test]
fn a_crowd_member_who_does_not_see_the_speaker_does_not_hear_it() {
    let mut sim = Sim::new();
    let ids: Vec<u16> = (0..120)
        .map(|i| sim.join_at(&format!("p{i}"), 100, 100))
        .collect();
    for _ in 0..5 {
        sim.advance();
    }
    sim.clear();

    sim.say(ids[0], "안녕");
    sim.advance();
    let mut deaf = 0;
    for &id in &ids[1..] {
        let sees = sim.clients[&id].others.contains_key(&ids[0]);
        assert_eq!(sim.last(id).len(), usize::from(sees));
        deaf += usize::from(!sees);
    }
    assert!(deaf > 0);
}

#[test]
fn five_lines_per_ten_seconds() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 100, 100);
    sim.tick(id);
    for _ in 0..6 {
        sim.say(id, "안녕");
    }
    sim.say(id, "   ");
    let msgs = sim.tick(id);
    assert_eq!(msgs.len(), 6);
    assert_eq!(
        msgs[5],
        ServerMsg::Reject {
            code: reject::CHAT_LIMIT
        }
    );

    for _ in 0..98 {
        sim.advance();
    }
    sim.say(id, "아직");
    assert!(heard(&mut sim, id).is_empty());
    sim.say(id, "이제");
    assert_eq!(heard(&mut sim, id), [(id, "이제".to_owned())]);
}

#[test]
fn banned_words_are_masked_on_the_way_out() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 100, 100);
    sim.tick(id);
    for (said, shown) in [
        ("what the fuck", "what the ****"),
        // 화면에는 "시발놈아"로 똑같이 보이는 것들.
        ("\u{1109}\u{1175}\u{1107}\u{1161}\u{11AF}놈아", "**놈아"),
        ("시\u{200D}발놈아", "**놈아"),
        ("시\u{AD}발놈아", "**놈아"),
    ] {
        sim.say(id, said);
        assert_eq!(heard(&mut sim, id), [(id, shown.to_owned())]);
    }
}

/// 말한 것을 `ids`가 들었는지.
fn hears(sim: &mut Sim, speaker: u16, ids: &[u16]) -> Vec<bool> {
    sim.advance_by(100);
    sim.say(speaker, "안녕");
    sim.advance();
    let heard = |id: &u16| {
        let chat = |msg: &ServerMsg| matches!(msg, ServerMsg::Chat { .. });
        sim.last(*id).iter().any(chat)
    };
    ids.iter().map(heard).collect()
}

#[test]
fn a_blocked_person_is_not_heard() {
    let mut sim = Sim::new();
    let me = sim.join_at("가", 100, 100);
    let friend = sim.join_at("나", 101, 100);
    let loud = sim.join_at("Loud", 102, 100);
    sim.advance_by(5);
    sim.block(me, "lOUD", true);
    sim.advance();
    assert_eq!(
        sim.clients[&me].blocked,
        ["Loud"],
        "쓰는 그대로의 이름으로 적는다"
    );
    assert_eq!(
        hears(&mut sim, loud, &[loud, me, friend]),
        [true, false, true]
    );
    assert_eq!(hears(&mut sim, friend, &[me]), [true]);
    assert_eq!(hears(&mut sim, me, &[loud]), [true], "나는 여전히 들린다");

    // 이미 차단했거나 차단하지 않은 사람이면 바뀌는 것이 없다.
    sim.block(me, "Loud", true);
    sim.block(me, "나", false);
    assert!(sim.tick(me).is_empty());

    // 나갔다 들어와도, 상대가 다시 접속해도 이어진다.
    let (save, other) = (sim.leave(me), sim.leave(loud));
    assert_eq!(save.blocked, ["Loud"]);
    let (me, loud) = (sim.join(save), sim.join(other));
    sim.advance_by(5);
    assert_eq!(sim.clients[&me].blocked, ["Loud"]);
    assert_eq!(hears(&mut sim, loud, &[me]), [false]);
    sim.block(me, "loud", false);
    sim.advance();
    assert!(sim.clients[&me].blocked.is_empty());
    assert_eq!(hears(&mut sim, loud, &[me]), [true]);
}

#[test]
fn up_to_a_hundred_people_can_be_blocked() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 100, 100);
    sim.advance();
    for nobody in ["", "가", &"긴".repeat(21), "a\0b", "a\nb", "a b", "😀"] {
        sim.block(id, nobody, true);
        assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND], "{nobody:?}");
    }
    for i in 0..100 {
        sim.block(id, &format!("p{i}"), true);
    }
    assert!(refusals(&sim.tick(id)).is_empty());
    sim.block(id, "p100", true);
    assert_eq!(refusals(&sim.tick(id)), [reject::BLOCK_LIMIT]);
    sim.block(id, "p7", false);
    sim.block(id, "p100", true);
    assert!(refusals(&sim.tick(id)).is_empty());
    assert_eq!(sim.leave(id).blocked.len(), 100);

    let flood = (0..300).map(|i| format!("p{}", i / 2)).collect();
    let id = sim.join(CharacterSave {
        blocked: flood,
        ..CharacterSave::new_guest("나".into(), 1)
    });
    assert_eq!(sim.leave(id).blocked.len(), 50, "겹친 이름은 한 번만");
}

#[test]
fn the_muted_cannot_speak_until_the_time_is_up() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 100, 100);
    sim.tick(id);
    sim.world.mute(id, 50);
    for _ in 0..50 {
        sim.say(id, "안녕");
        assert_eq!(refusals(&sim.tick(id)), [reject::MUTED]);
    }
    sim.say(id, "안녕");
    assert_eq!(heard(&mut sim, id).len(), 1);
    sim.world.mute(id, u32::MAX);
    sim.say(id, "안녕");
    assert_eq!(refusals(&sim.tick(id)), [reject::MUTED]);
    sim.world.mute(id, 0);
    sim.say(id, "안녕");
    assert_eq!(heard(&mut sim, id).len(), 1);
    sim.world.mute(9999, 10);
}

#[test]
fn the_muted_are_told_how_long_is_left_before_the_refusal() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 100, 100);
    sim.tick(id);
    for (ticks, left) in [(1, 1), (600, 1), (601, 2), (6000, 10)] {
        sim.world.mute(id, ticks);
        sim.say(id, "안녕");
        let told = ServerMsg::Chat {
            channel: channel::SYSTEM,
            id: 0,
            name: String::new(),
            text: format!("{left}분 뒤에 말할 수 있습니다"),
        };
        let code = reject::MUTED;
        assert_eq!(sim.tick(id), [told, ServerMsg::Reject { code }]);
    }
}

#[test]
fn announcements_reach_the_right_people() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 10, 10);
    let far = sim.join_at("나", 200, 200);
    sim.advance();
    let chat = |channel, name: &str, text: &str| ServerMsg::Chat {
        channel,
        id: 0,
        name: name.to_owned(),
        text: text.to_owned(),
    };
    sim.world.tell(id, "혼자만");
    sim.world.notice("모두에게");
    let (alone, all) = (
        chat(channel::SYSTEM, "", "혼자만"),
        chat(channel::NOTICE, "공지", "모두에게"),
    );
    assert_eq!(sim.tick(id), [alone, all.clone()]);
    assert_eq!(sim.last(far), [all]);
    sim.world.tell(9999, "없는 사람");
}

#[test]
fn the_last_ten_lines_are_kept_for_reports() {
    let mut sim = Sim::new();
    let id = sim.join_at("Tiger", 100, 100);
    sim.tick(id);
    assert!(sim.world.chat_log("Tiger").is_empty());
    let quiet = |sim: &mut Sim, i: u32| {
        sim.say(id, &format!("시발 {i}"));
        sim.advance_by(20);
    };
    for i in 0..12 {
        quiet(&mut sim, i);
    }
    let expected: Vec<String> = (2..12).map(|i| format!("시발 {i}")).collect();
    assert_eq!(sim.world.chat_log("tiger"), expected, "가리지 않은 말");
    // 남이 듣지 못한 말은 남기지 않는다.
    sim.world.mute(id, 10);
    sim.say(id, "들리지 않는 말");
    assert_eq!(sim.world.chat_log("Tiger"), expected);

    sim.leave(id);
    sim.advance_by(LOG_TICKS - 1);
    assert_eq!(sim.world.chat_log("Tiger"), expected);
    sim.advance_by(2 * crate::entry::REMEMBER_TICKS);
    assert!(sim.world.chat_log("Tiger").is_empty());

    // 접속해 있으면 오래돼도 잊지 않는다.
    let id = sim.join_at("Tiger", 100, 100);
    sim.say(id, "안녕");
    let save = sim.leave(id);
    sim.join(save);
    sim.advance_by(2 * LOG_TICKS);
    assert_eq!(sim.world.chat_log("Tiger"), ["안녕"]);
}

#[test]
fn a_reused_name_does_not_inherit_what_was_said_before() {
    let mut sim = Sim::new();
    let id = sim.join_at("Tiger", 100, 100);
    sim.say(id, "앞사람의 말");
    sim.leave(id);
    sim.world.forget_withdrawn("tiger");
    assert!(sim.world.chat_log("Tiger").is_empty());

    let id = sim.join_at("Tiger", 100, 100);
    sim.say(id, "새 사람의 말");
    assert_eq!(sim.world.chat_log("Tiger"), ["새 사람의 말"]);
}
