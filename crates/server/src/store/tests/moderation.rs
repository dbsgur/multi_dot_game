use super::*;

on_both_stores!(
    penalties_end_on_time_or_when_lifted,
    reports_are_limited_by_hour_and_by_person,
    reports_wait_until_they_are_closed,
);

async fn penalties_end_on_time_or_when_lifted(f: Fixture) {
    let id = f.member("나그네", "hero").await;
    let standing = async || f.store.standing(token("나그네")).await.unwrap().unwrap();
    let punish = async |kind, minutes, reason: &str| {
        let entry = entry("punish", Some(minutes), reason);
        f.store.punish(kind, id, &entry).await.unwrap()
    };
    assert_eq!((standing().await.ban, standing().await.mute), (None, None));

    assert!(punish(PenaltyKind::Ban, 60, "욕설").await);
    assert!(punish(PenaltyKind::Mute, 10, "").await);
    let now = standing().await;
    let (ban, mute) = (now.ban.unwrap(), now.mute.unwrap());
    assert_eq!((ban.reason.as_str(), mute.reason.as_str()), ("욕설", ""));
    let about = |left: Duration, minutes: u64| {
        let expected = Duration::from_secs(60 * minutes);
        left <= expected && left + Duration::from_secs(5) > expected
    };
    assert!(
        about(ban.left, 60) && about(mute.left, 10),
        "{ban:?} {mute:?}"
    );
    let (_, loaded) = f.store.load(token("나그네")).await.unwrap().unwrap();
    assert!(loaded.ban.is_some());
    assert!(
        f.store
            .account("hero")
            .await
            .unwrap()
            .unwrap()
            .ban
            .is_some()
    );

    f.pass(Duration::from_secs(11 * 60)).await;
    let now = standing().await;
    assert!(now.mute.is_none(), "시간이 지나면 풀린다");
    assert!(about(now.ban.unwrap().left, 49));
    assert!(punish(PenaltyKind::Ban, 0, "오해").await);
    assert_eq!(standing().await.ban, None);

    let gone = entry("ban", Some(1), "");
    let punished = f.store.punish(PenaltyKind::Ban, id + 1, &gone).await;
    assert!(!punished.unwrap());
    let log = f.log().await;
    assert_eq!(log.len(), 3, "{log:?}");
    let latest = ("운영", "punish", Some("나그네"), Some(0), "오해");
    let (actor, action, target, minutes, reason) = &log[0];
    let first = (
        actor.as_str(),
        action.as_str(),
        target.as_deref(),
        *minutes,
        reason.as_str(),
    );
    assert_eq!(first, latest);
}

fn report(reporter: CharacterId, target: &str) -> NewReport {
    NewReport {
        reporter,
        target: target.to_owned(),
        reason: protocol::report::SPAM,
        text: "계속 도배해요".to_owned(),
        lines: vec!["하나".to_owned(), "둘".to_owned()],
    }
}

async fn reports_are_limited_by_hour_and_by_person(f: Fixture) {
    let (me, other) = (f.guest("나그네").await, f.guest("이웃").await);
    for i in 0..6 {
        f.guest(&format!("악당{i}")).await;
    }
    let ask = async |who, name: &str| f.store.report(&report(who, name)).await.unwrap();
    assert_eq!(ask(me, "없는이름").await, Reported::NoSuchName);
    assert_eq!(ask(me, "나그네").await, Reported::Myself);
    for i in 0..5 {
        assert_eq!(ask(me, &format!("악당{i}")).await, Reported::Yes);
    }
    assert_eq!(ask(me, "악당0").await, Reported::Again);
    assert_eq!(ask(me, "악당5").await, Reported::TooMany);
    assert_eq!(ask(other, "악당0").await, Reported::Yes);

    f.pass(HOUR).await;
    assert_eq!(ask(me, "악당0").await, Reported::Again);
    assert_eq!(ask(me, "악당5").await, Reported::Yes);
    f.pass(DAY).await;
    assert_eq!(ask(me, "악당0").await, Reported::Yes);
}

async fn reports_wait_until_they_are_closed(f: Fixture) {
    let me = f.guest("나그네").await;
    let bad = f.member("Villain", "villain").await;
    f.guest("악당").await;
    assert_eq!(f.store.open_reports(10).await.unwrap().0, 0);
    for name in ["villain", "악당"] {
        let reported = f.store.report(&report(me, name)).await.unwrap();
        assert_eq!(reported, Reported::Yes);
    }
    // 신고한 뒤에 탈퇴해도 신고는 남는다.
    assert!(f.store.withdraw(bad, &password("a")).await.unwrap());

    let (total, open) = f.store.open_reports(1).await.unwrap();
    assert_eq!((total, open.len()), (2, 1));
    let first = &open[0];
    assert_eq!(
        (first.reporter.as_str(), first.target.as_str()),
        ("나그네", "Villain")
    );
    assert_eq!((first.reason, first.text.as_str()), (1, "계속 도배해요"));
    assert_eq!(first.lines, ["하나", "둘"]);
    assert!(first.at.elapsed().unwrap_or_default() < Duration::from_secs(5));

    assert!(f.store.close_report(first.id, "운영").await.unwrap());
    assert!(!f.store.close_report(first.id, "운영").await.unwrap());
    assert!(!f.store.close_report(9999, "운영").await.unwrap());
    let (total, open) = f.store.open_reports(10).await.unwrap();
    assert_eq!((total, open[0].target.as_str()), (1, "악당"));
    let log = f.log().await;
    let closed = (
        "운영",
        "close_report",
        Some("Villain"),
        format!("#{}", first.id),
    );
    assert_eq!(log.len(), 1);
    let (actor, action, target, _, reason) = log[0].clone();
    assert_eq!((&*actor, &*action, target.as_deref(), reason), closed);
}
