use protocol::slot;
use rand::SeedableRng;

use super::*;
use crate::testing::{Fake, stack};

const GLAIVE: u8 = 1;
const STAFF: u8 = 6;
/// 2레벨과 28레벨 몬스터.
const INK_DROP: u8 = 1;
const EBONY_TIGER: u8 = 9;

/// 한 무기만 쓰고 체력이 30% 아래면 물러나는 봇. 맞힐 것이 있을 때만 스킬을 쓴다.
fn hunter() -> Hunter {
    let rng = SmallRng::seed_from_u64(1);
    let mut hunter = Hunter::new(Place::Anywhere, Pilgrim::new(false), rng);
    (hunter.reckless, hunter.flee_below) = (false, 30);
    (hunter.arms.swaps, hunter.arms.whiffs) = (false, false);
    hunter.errands = Errands::new(false);
    hunter
}

#[tokio::test(start_paused = true)]
async fn walks_around_the_wall_until_the_monster_is_within_reach() {
    for (weapon, reach) in [(GLAIVE, 2), (STAFF, 5)] {
        // 벽 너머에 있고 틈은 (100, 200)뿐이다.
        let mut fake = Fake::new(weapon, 1, (90, 196));
        let mut hunter = hunter();
        fake.monster(9, INK_DROP, (110, 196));
        fake.monster(8, EBONY_TIGER, (90, 198));
        let mut steps = 0;
        while fake.walk(hunter.next_dir(fake.scene())) {
            steps += 1;
        }
        assert_eq!(distance(fake.at, (110, 196)), reach);
        assert!(steps >= 18, "{steps}");
    }
}

#[tokio::test(start_paused = true)]
async fn runs_to_town_when_weak_and_returns_when_rested() {
    let mut fake = Fake::new(GLAIVE, 1, (102, 120));
    let mut hunter = hunter();
    fake.monster(9, INK_DROP, (101, 120));
    assert!(!fake.walk(hunter.next_dir(fake.scene())));
    fake.hurt(0.2);
    while fake.walk(hunter.next_dir(fake.scene())) {
        assert_eq!(hunter.next_act(fake.scene()), None);
    }
    assert!(in_town(fake.at));
    fake.hurt(0.8);
    hunter.next_act(fake.scene());
    assert!(!fake.walk(hunter.next_dir(fake.scene())), "아직 쉰다");
    fake.hurt(0.95);
    assert!(fake.walk(hunter.next_dir(fake.scene())));
    while fake.walk(hunter.next_dir(fake.scene())) {}
    assert!(!in_town(fake.at));
    assert!(hunter.next_act(fake.scene()).is_some());
}

#[tokio::test(start_paused = true)]
async fn a_full_bag_is_sold_before_hunting_again() {
    let mut fake = Fake::new(GLAIVE, 1, (102, 120));
    let mut hunter = hunter();
    // 어깨너머로 주운 장비들. 모두 지금 든 것만 못하다.
    fake.items
        .extend((2..22).map(|uid| stack(uid, 1, slot::BAG)));
    fake.update();
    while fake.walk(hunter.next_dir(fake.scene())) {}
    assert!(in_town(fake.at));
    let sold = std::iter::from_fn(|| {
        let ClientMsg::Sell { uid } = hunter.next_act(fake.scene())? else {
            panic!("팔기만 해야 한다");
        };
        fake.items.retain(|stack| stack.uid != uid);
        fake.update();
        Some(uid)
    });
    assert_eq!(sold.count(), 20);
    assert!(fake.walk(hunter.next_dir(fake.scene())), "다시 나간다");
    assert!(!hunter.homeward);
}

#[tokio::test(start_paused = true)]
async fn never_attacks_from_inside_the_town() {
    let mut fake = Fake::new(GLAIVE, 1, (104, 120));
    let mut hunter = hunter();
    fake.monster(9, INK_DROP, (103, 120));
    for _ in 0..2 {
        assert_eq!(hunter.next_act(fake.scene()), None);
        let dir = hunter.next_dir(fake.scene());
        assert_eq!(fake.walk(dir), dir.is_some());
        fake.at = (104, 120);
    }
}

#[tokio::test(start_paused = true)]
async fn an_untouchable_monster_is_left_alone_for_a_while() {
    let mut fake = Fake::new(STAFF, 1, (90, 60));
    let mut hunter = hunter();
    let aims = |act| match act {
        Some(ClientMsg::Attack { target } | ClientMsg::Skill { target, .. }) => Some(target),
        _ => None,
    };
    fake.monster(9, INK_DROP, (91, 60));
    fake.monster(10, INK_DROP, (94, 60));
    assert_eq!(aims(hunter.next_act(fake.scene())), Some(9));
    hunter.rejected(reject::NOT_FOUND);
    tokio::time::advance(Duration::from_secs(2)).await;
    assert_eq!(aims(hunter.next_act(fake.scene())), Some(10));
}

#[tokio::test(start_paused = true)]
async fn turns_on_the_attacker_before_reaching_the_target() {
    let mut fake = Fake::new(GLAIVE, 1, (90, 60));
    let mut hunter = hunter();
    fake.monster(9, INK_DROP, (96, 60));
    fake.walk(hunter.next_dir(fake.scene()));
    fake.monster(8, EBONY_TIGER, (91, 61));
    hunter.hurt_by(8);
    assert!(hunter.next_act(fake.scene()).is_some());
    assert_eq!(hunter.arms.engaged, Some(8));
    hunter.hurt_by(9);
    assert_eq!(hunter.target, Some(8), "싸우던 상대를 바꾸지 않는다");
}

#[tokio::test(start_paused = true)]
async fn roams_the_zone_of_its_prey_when_nothing_is_in_sight() {
    let mut fake = Fake::new(GLAIVE, 1, (128, 128));
    let mut hunter = hunter();
    let mut outside = 0;
    for _ in 0..500 {
        hunter.next_act(fake.scene());
        fake.walk(hunter.next_dir(fake.scene()));
        outside += u32::from(Place::Zone(1).holds(fake.at));
    }
    assert!(outside > 150, "{outside}");
}

#[tokio::test(start_paused = true)]
async fn in_a_chosen_zone_only_what_lives_there_is_hunted() {
    // 초급 사냥터에 사는 것과 고급 사냥터에 사는 것.
    let mut fake = Fake::new(GLAIVE, 1, (128, 128));
    fake.monster(9, INK_DROP, (128, 100));
    fake.monster(8, EBONY_TIGER, (128, 102));
    for (place, target) in [
        (Place::Anywhere, 9),
        (Place::Zone(1), 9),
        (Place::Zone(3), 8),
    ] {
        let mut hunter = hunter();
        hunter.place = place;
        let picked = hunter.pick_target(fake.scene());
        assert_eq!(picked.map(|(id, _)| id), Some(target), "{place:?}");
    }

    // 보이는 것이 없으면 멀어도 찾아가고, 가서는 그 안에 머문다.
    let mut fake = Fake::new(GLAIVE, 1, (128, 128));
    let mut hunter = hunter();
    hunter.place = Place::Zone(3);
    let mut inside = Vec::new();
    for _ in 0..500 {
        hunter.next_act(fake.scene());
        fake.walk(hunter.next_dir(fake.scene()));
        inside.push(hunter.place.holds(fake.at));
    }
    let arrived = inside.iter().position(|&inside| inside).unwrap();
    assert!(arrived < 200, "{arrived}");
    let stayed = inside[arrived..].iter().filter(|&&inside| inside).count();
    assert!(stayed > 200, "{stayed}");
}

#[tokio::test(start_paused = true)]
async fn the_reckless_pick_on_the_strong_and_never_turn_back() {
    let mut fake = Fake::new(GLAIVE, 1, (90, 60));
    let mut hunter = hunter();
    fake.potions = [5, 5];
    fake.monster(9, INK_DROP, (91, 60));
    // 5레벨 몬스터.
    fake.monster(8, 2, (92, 60));
    hunter.pick_target(fake.scene());
    assert_eq!(hunter.target, Some(9));
    (hunter.reckless, hunter.target) = (true, None);
    fake.hurt(0.1);
    assert!(!fake.walk(hunter.next_dir(fake.scene())));
    assert_eq!(hunter.target, Some(8));
    assert!(!hunter.homeward);
    let act = hunter.next_act(fake.scene());
    assert!(!matches!(act, None | Some(ClientMsg::UsePotion { .. })));
}

#[tokio::test(start_paused = true)]
async fn a_veteran_goes_home_to_be_reborn_and_comes_back_with_first_gear() {
    let mut fake = Fake::new(GLAIVE, 30, (102, 120));
    // 21레벨부터 드는 언월도.
    fake.items[0].item = 5;
    fake.update();
    let mut settled = hunter();
    settled.next_dir(fake.scene());
    assert!(!settled.homeward, "환생하지 않는 봇은 그대로 사냥한다");

    let mut hunter = hunter();
    hunter.pilgrim = Pilgrim::new(true);
    while fake.walk(hunter.next_dir(fake.scene())) {}
    assert!(in_town(fake.at) && hunter.homeward);
    // 될 리 없는 것을 먼저, 그다음에 진짜로 청한다.
    let mut wishes = std::iter::from_fn(|| hunter.next_act(fake.scene()));
    let is_wish = |act: &ClientMsg| matches!(act, ClientMsg::Rebirth { .. });
    assert!(wishes.by_ref().take(2).all(|act| is_wish(&act)));

    (fake.level, fake.items[0].slot) = (1, slot::BAG);
    fake.items.push(stack(2, GLAIVE, slot::MAIN));
    fake.items.push(stack(3, 55, slot::BAG));
    fake.greet(&[0; 9]);
    hunter.reborn();
    let act = hunter.next_act(fake.scene());
    let robe = slot::ARMOR;
    assert_eq!(act, Some(ClientMsg::Equip { uid: 3, slot: robe }));
    fake.items[2].slot = robe;
    fake.update();
    assert_eq!(hunter.next_act(fake.scene()), None, "좋은 언월도는 남긴다");
    assert!(fake.walk(hunter.next_dir(fake.scene())), "다시 나간다");
}
