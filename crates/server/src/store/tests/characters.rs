use super::*;

on_both_stores!(
    everything_the_game_changes_comes_back,
    a_late_save_does_not_undo_a_newer_one,
    rights_survive_a_save,
    guests_who_stay_away_are_deleted,
    a_guest_who_was_just_reborn_is_not_one_who_never_played,
);

async fn everything_the_game_changes_comes_back(f: Fixture) {
    let new = CharacterSave {
        hp: 140_000,
        visited: 0b10111,
        boons: Boons {
            slots: 1,
            powers: [0, 0, 0, 0, 0, 0, 0, 0, u16::MAX],
            ..Boons::default()
        },
        ..CharacterSave::new_guest("검객Aa1".to_owned(), 9)
    };
    f.store.create(token("a"), &new, None).await.unwrap();
    let id = f.store.find(token("a")).await.unwrap().unwrap();
    let load = async || f.store.load(token("a")).await.unwrap().unwrap().0;
    assert_eq!(load().await, new);

    let request = played(id, 1, 30);
    f.store.save(&[&request]).await.unwrap();
    let expected = CharacterSave {
        name: "검객Aa1".to_owned(),
        admin: false,
        ..request.save
    };
    assert_eq!(load().await, expected);
    assert!(f.store.load(token("b")).await.unwrap().is_none());
    assert!(f.store.standing(token("b")).await.unwrap().is_none());
}

async fn a_late_save_does_not_undo_a_newer_one(f: Fixture) {
    let id = f.guest("나그네").await;
    f.store.save(&[&played(id, 5, 9)]).await.unwrap();
    f.store.save(&[&played(id, 4, 8)]).await.unwrap();
    let (save, _) = f.store.load(token("나그네")).await.unwrap().unwrap();
    assert_eq!(save.level, 9);
}

async fn rights_survive_a_save(f: Fixture) {
    let id = f.member("나그네", "hero").await;
    assert!(f.set_admin(id, true).await);
    let save = SaveRequest {
        save: CharacterSave {
            admin: false,
            ..played(id, 1, 2).save
        },
        ..played(id, 1, 2)
    };
    f.store.save(&[&save]).await.unwrap();
    let (save, standing) = f.store.load(token("나그네")).await.unwrap().unwrap();
    assert!(save.admin && standing.admin && !save.guest && !standing.guest);
    let profile = f.store.profile(id).await.unwrap().unwrap();
    assert_eq!((profile.name.as_str(), profile.level), ("나그네", 2));
    assert_eq!(profile.account.as_deref(), Some("hero"));
    assert!(profile.last_seen_at >= profile.created_at);

    assert!(f.set_admin(id, false).await);
    assert!(!f.set_admin(id + 1, true).await);
    let standing = f.store.standing(token("나그네")).await.unwrap();
    assert!(!standing.unwrap().admin);
    assert_eq!(f.log().await.len(), 2);
}

async fn guests_who_stay_away_are_deleted(f: Fixture) {
    const MOMENT: Duration = Duration::from_secs(60);
    let played_guest = async |name| {
        let id = f.guest(name).await;
        f.store.save(&[&played(id, 1, 2)]).await.unwrap();
        id
    };
    f.guest("새내기").await;
    played_guest("해본이").await;
    let online = f.guest("접속중").await;
    f.member("회원", "member").await;
    let clean = async || f.store.delete_stale_guests(&[online]).await.unwrap();

    f.pass(DAY - MOMENT).await;
    assert_eq!(clean().await, 0);
    f.pass(2 * MOMENT).await;
    assert_eq!(clean().await, 1, "경험치가 없으면 하루");
    assert!(!f.works("새내기").await);
    f.guest("새내기").await;

    f.pass(29 * DAY - 2 * MOMENT).await;
    f.store.load(token("새내기")).await.unwrap().unwrap();
    assert_eq!(clean().await, 0);
    f.pass(2 * MOMENT).await;
    assert_eq!(clean().await, 1, "해 본 게스트는 30일");
    for (name, left) in [
        ("해본이", false),
        ("새내기", true),
        ("접속중", true),
        ("회원", true),
    ] {
        assert_eq!(f.works(name).await, left, "{name}");
    }
}

async fn a_guest_who_was_just_reborn_is_not_one_who_never_played(f: Fixture) {
    let none = Boons::default();
    let cooldowns = [0, 0, 0, 0, 1, 0, 0, 0, 0];
    let powers = [0, 0, 0, 0, 0, 0, 0, 0, 1];
    let reborn = [
        ("무기칸", Boons { slots: 1, ..none }),
        ("이동", Boons { speed: 1, ..none }),
        ("재사용", Boons { cooldowns, ..none }),
        ("공격력", Boons { powers, ..none }),
    ];
    for (name, boons) in reborn {
        let id = f.guest(name).await;
        let mut request = played(id, 1, 1);
        (request.save.exp, request.save.boons) = (0, boons);
        f.store.save(&[&request]).await.unwrap();
    }
    // 저장된 적은 있어도 경험치를 얻은 적이 없다.
    let id = f.guest("새내기").await;
    let mut request = played(id, 1, 1);
    (request.save.exp, request.save.boons) = (0, none);
    f.store.save(&[&request]).await.unwrap();

    let clean = async || f.store.delete_stale_guests(&[]).await.unwrap();
    f.pass(2 * DAY).await;
    assert_eq!(clean().await, 1);
    assert!(!f.works("새내기").await);
    for (name, _) in reborn {
        assert!(f.works(name).await, "{name}");
    }
    f.pass(29 * DAY).await;
    assert_eq!(clean().await, 4, "30일 규칙은 그대로다");
}
