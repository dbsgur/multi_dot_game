//! 창구에 맡기는 일과 그 결과.

use super::*;

fn operator(name: &str) -> CharacterSave {
    CharacterSave {
        admin: true,
        name: name.into(),
        ..save_at(127)
    }
}

#[test]
fn orders_are_seen_only_by_operators_and_never_said() {
    let mut f = fixture();
    let mut player = f.join(1, save_at(126), 64);
    let mut operator = f.join(2, operator("운영"), 64);
    f.game.tick();
    f.chat(&player, "/정지 운영 10");
    f.chat(&player, "  /도움");
    f.chat(&operator, "/정지 가나 10");
    f.game.tick();
    let unknown = (channel::SYSTEM, "모르는 명령입니다".to_owned());
    assert_eq!(player.heard(), [unknown.clone(), unknown]);
    assert_eq!(operator.heard(), []);
    let request = f.inbox.next_order().unwrap();
    assert!(matches!(&request.job, Job::Order { by, line }
        if by == "운영" && line == "/정지 가나 10"));
    assert!(f.inbox.next_order().is_none());

    f.game.handle(Command::Answer {
        session: request.session,
        lines: vec!["했습니다".into()],
    });
    f.game.tick();
    assert_eq!(operator.heard(), [(channel::SYSTEM, "했습니다".to_owned())]);
    assert_eq!(player.heard(), []);

    // 권한을 거두면 바로 듣지 않는다.
    f.game.handle(Command::SetAdmin {
        character: 2,
        admin: false,
    });
    f.chat(&operator, "/도움");
    assert!(f.inbox.next_order().is_none());
}

#[test]
fn a_report_carries_what_the_other_said() {
    let mut f = fixture();
    let bad = CharacterSave {
        name: "Villain".into(),
        ..save_at(127)
    };
    let (mut me, bad) = (f.join(1, save_at(126), 64), f.join(2, bad, 64));
    for i in 0..3 {
        f.chat(&bad, &format!("나쁜 말 {i}"));
    }
    f.game.handle(Command::Leave {
        session: bad.session,
    });
    let report = |reason, text: &str| ClientMsg::Report {
        name: "villain".into(),
        reason,
        text: text.into(),
    };
    f.send(&me, report(99, &"가".repeat(200)));
    let Some(Job::Report(filed)) = f.inbox.next_report().map(|request| request.job) else {
        panic!("신고가 맡겨지지 않음");
    };
    assert_eq!(filed.lines, ["나쁜 말 0", "나쁜 말 1", "나쁜 말 2"]);
    assert_eq!((filed.reporter, filed.reason), (1, report::OTHER));
    assert_eq!(filed.text.chars().count(), MAX_NOTE);

    // 답을 받기 전에 계속 보내면 더 맡지 않는다.
    f.game.tick();
    me.read();
    for _ in 0..10 {
        f.send(&me, report(0, ""));
    }
    f.game.tick();
    let mut filed = 0;
    while f.inbox.next_report().is_some() {
        filed += 1;
    }
    assert_eq!(filed, usize::from(MAX_PENDING) - 1);
    assert_eq!(me.heard().len(), 11 - usize::from(MAX_PENDING));
}

#[test]
fn an_operator_who_arrives_asks_for_waiting_reports() {
    let mut f = fixture();
    let mut player = f.join(1, save_at(126), 64);
    assert!(f.inbox.next_report().is_none(), "보통 사람은 묻지 않는다");
    let mut arrived = f.join(2, operator("운영"), 64);
    let set_admin = |f: &mut Fixture, admin| {
        let character = 1;
        f.game.handle(Command::SetAdmin { character, admin });
    };
    set_admin(&mut f, true);
    for session in [arrived.session, player.session] {
        let request = f.inbox.next_report().unwrap();
        assert!(matches!(request.job, Job::Backlog) && request.session == session);
        f.game.handle(Command::Answer {
            session,
            lines: Vec::new(),
        });
    }
    f.game.tick();
    assert_eq!(arrived.heard(), [], "밀린 것이 없으면 조용하다");
    assert_eq!(player.heard().len(), 1);

    let news = |f: &mut Fixture| {
        f.game.handle(Command::TellOperators("새 신고".into()));
        f.game.tick();
    };
    news(&mut f);
    let told = [(channel::SYSTEM, "새 신고".to_owned())];
    assert_eq!(
        (arrived.heard(), player.heard()),
        (told.to_vec(), told.to_vec())
    );
    set_admin(&mut f, false);
    assert!(f.inbox.next_report().is_none());
    news(&mut f);
    assert_eq!(arrived.heard(), told);
    let last = player.heard().pop().unwrap().1;
    assert!(last.contains("없어졌습니다"), "{last}");
}
