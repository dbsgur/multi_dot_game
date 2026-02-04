use super::*;

on_both_stores!(
    names_and_ids_belong_to_one_person,
    registering_keeps_the_character_and_replaces_the_token,
    only_the_five_latest_tokens_work,
    a_new_password_ends_every_token,
    a_reset_password_ends_every_token,
    a_withdrawn_character_is_gone_for_good,
);

#[test]
fn tokens_are_long_and_unique() {
    let (a, b) = (new_token().unwrap(), new_token().unwrap());
    assert_eq!(a.len(), 43);
    assert_ne!(a, b);
}

async fn names_and_ids_belong_to_one_person(f: Fixture) {
    f.member("Hero", "hero").await;
    let create = async |name: &str, id: Option<&str>| {
        let save = CharacterSave::new_guest(name.to_owned(), 1);
        let account = id.map(account);
        let created = f.store.create(token("새것"), &save, account.as_ref());
        created.await.unwrap()
    };
    assert_eq!(create("hERO", None).await, Created::NameTaken);
    assert_eq!(create("hERO", Some("other")).await, Created::NameTaken);
    assert_eq!(create("나그네", Some("hero")).await, Created::IdTaken);
    assert!(!f.works("새것").await, "못 만들었으면 토큰도 없다");
    // 아이디가 겹쳐 만들지 못한 캐릭터가 이름을 차지하고 있지 않다.
    assert_eq!(create("나그네", None).await, Created::Yes);

    let (_, name) = f.store.find_name("HERO").await.unwrap().unwrap();
    assert_eq!(name, "Hero");
    assert!(f.store.find_name("없음").await.unwrap().is_none());
    let found = f.store.account("hero").await.unwrap().unwrap();
    assert_eq!((found.name.as_str(), found.ban), ("Hero", None));
    assert!(found.password == password("a"));
    assert!(f.store.account("other").await.unwrap().is_none());
}

async fn registering_keeps_the_character_and_replaces_the_token(f: Fixture) {
    let id = f.guest("나그네").await;
    f.member("Hero", "hero").await;
    let register = async |old: &str, id: &str, new: &str| {
        let account = account(id);
        let registered = f.store.register(token(old), &account, token(new)).await;
        registered.unwrap()
    };
    assert_eq!(register("나그네", "hero", "x").await, Registered::IdTaken);
    let standing = f.store.standing(token("나그네")).await.unwrap().unwrap();
    assert!(standing.guest && !f.works("x").await, "그대로 게스트다");

    let owner = f.store.owner(token("나그네")).await.unwrap().unwrap();
    assert!(owner.account.is_none());
    assert_eq!(
        register("나그네", "traveler", "새것").await,
        Registered::Yes
    );
    assert!(!f.works("나그네").await, "옛 토큰은 무효다");
    let owner = f.store.owner(token("새것")).await.unwrap().unwrap();
    assert_eq!((owner.character, owner.name.as_str()), (id, "나그네"));
    assert_eq!(owner.account.unwrap().0, "traveler");
    let (save, standing) = f.store.load(token("새것")).await.unwrap().unwrap();
    assert!(!save.guest && !standing.guest);

    assert_eq!(register("새것", "third", "y").await, Registered::NotGuest);
    assert_eq!(register("나그네", "third", "y").await, Registered::NotGuest);
}

async fn only_the_five_latest_tokens_work(f: Fixture) {
    let id = f.member("나그네", "hero").await;
    f.member("이웃", "neighbor").await;
    for i in 1..=6 {
        assert!(f.add_token(id, "a", &i.to_string()).await);
    }
    for (name, works) in [("나그네", false), ("1", false), ("2", true), ("6", true)] {
        assert_eq!(f.works(name).await, works, "{name}");
    }
    assert!(f.works("이웃").await, "다른 사람의 토큰은 세지 않는다");

    assert!(f.store.remove_token(token("4")).await.unwrap());
    assert!(!f.store.remove_token(token("4")).await.unwrap());
    assert!(!f.works("4").await && f.works("5").await);
    assert!(
        !f.add_token(id, "b", "7").await,
        "그사이 비밀번호가 바뀌었다"
    );
    assert!(!f.works("7").await);
}

async fn a_new_password_ends_every_token(f: Fixture) {
    let id = f.member("나그네", "hero").await;
    assert!(f.add_token(id, "a", "둘").await);
    let change = async |checked: &str, new: &str, to: &str| {
        let (checked, new) = (password(checked), password(new));
        let changed = f.store.change_password(id, &checked, &new, token(to));
        changed.await.unwrap()
    };
    assert!(!change("틀림", "b", "x").await);
    assert!(f.works("나그네").await && !f.works("x").await);
    assert!(change("a", "b", "새것").await);
    for (name, works) in [("나그네", false), ("둘", false), ("새것", true)] {
        assert_eq!(f.works(name).await, works, "{name}");
    }
    assert!(
        !change("a", "c", "x").await,
        "확인한 비밀번호가 이미 옛것이다"
    );
}

async fn a_reset_password_ends_every_token(f: Fixture) {
    let (id, guest) = (f.member("나그네", "hero").await, f.guest("손님").await);
    let reset = async |character| {
        let (entry, new) = (entry("reset_password", None, ""), password("b"));
        let reset = f.store.reset_password(character, &new, &entry).await;
        reset.unwrap()
    };
    assert!(!reset(guest).await, "게스트는 비밀번호가 없다");
    assert!(f.log().await.is_empty(), "하지 않은 일은 적지 않는다");
    assert!(reset(id).await);
    assert!(!f.works("나그네").await && f.works("손님").await);
    let found = f.store.account("hero").await.unwrap().unwrap();
    assert!(found.password == password("b"));
    assert_eq!(f.log().await.len(), 1);
}

async fn a_withdrawn_character_is_gone_for_good(f: Fixture) {
    let id = f.member("나그네", "hero").await;
    let other = f.guest("이웃").await;
    assert!(!f.store.withdraw(id, &password("b")).await.unwrap());
    assert!(!f.store.withdraw(other, &password("a")).await.unwrap());
    assert!(f.works("나그네").await && f.works("이웃").await);

    assert!(f.store.withdraw(id, &password("a")).await.unwrap());
    let requests = [played(id, 9, 5), played(other, 10, 5)];
    f.store.save(&[&requests[0], &requests[1]]).await.unwrap();
    assert!(!f.works("나그네").await);
    assert!(f.store.find_name("나그네").await.unwrap().is_none());
    assert!(f.store.account("hero").await.unwrap().is_none());
    assert!(f.store.profile(id).await.unwrap().is_none());
    let (save, _) = f.store.load(token("이웃")).await.unwrap().unwrap();
    assert_eq!(save.level, 5, "함께 저장한 사람은 저장된다");

    // 이름과 아이디를 다시 쓰는 사람은 다른 캐릭터다.
    let again = f.member("나그네", "hero").await;
    assert_ne!(again, id);
    f.store.save(&[&played(id, 11, 6)]).await.unwrap();
    let (save, _) = f.store.load(token("나그네")).await.unwrap().unwrap();
    assert_eq!(save.level, 1);
}
