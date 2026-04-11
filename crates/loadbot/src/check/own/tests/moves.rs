//! 이동 스킬.

use super::*;

/// 질풍보: 언월도의 이동 스킬. 네 칸을 가고 마력 6이 들며 8초 뒤에 다시 쓴다.
const STRIDE: u8 = 82;
const MP: u16 = 6;
const COOLDOWN_MS: u32 = 8000;

/// `from`에서 이동 스킬이 받아들여졌다.
fn cast(from: Pos) -> [ServerMsg; 2] {
    let skill = STRIDE;
    let (x, y) = from;
    [
        ServerMsg::Cooldown {
            skill,
            ms: COOLDOWN_MS,
        },
        ServerMsg::SkillFx {
            src: ME,
            skill,
            x,
            y,
        },
    ]
}

/// `from`에서 이동 스킬을 써 `to`로 옮겨졌다.
fn strode(from: Pos, to: Pos) -> Vec<ServerMsg> {
    [&cast(from)[..], &[teleport(ME, to)]].concat()
}

#[test]
fn a_move_is_paid_for_and_carries_me_straight_as_far_as_it_goes() {
    let moved = |to| judge(&strode(FIELD, to), |t| t.mp -= MP);
    for to in [(94, 128), (91, 128), (86, 128), (90, 124), (90, 132)] {
        assert_eq!(moved(to), [], "{to:?}");
    }
    let wrong = [Violation::BadLeap];
    assert_eq!(moved((95, 128)), wrong, "다섯 칸");
    assert_eq!(moved((91, 129)), wrong, "비스듬히");
    assert_eq!(moved((93, 127)), wrong);
    assert_eq!(moved(FIELD), wrong, "제자리");
    // 받아들여졌으면 반드시 옮겨지고, 마력을 치른다.
    assert_eq!(judge(&cast(FIELD), |t| t.mp -= MP), wrong);
    let free = judge(&strode(FIELD, (94, 128)), |_| {});
    assert_eq!(free, [Violation::UnexplainedVitals]);
    // 쓴 자리는 내가 선 자리다.
    let elsewhere = judge(&strode((91, 128), (95, 128)), |t| t.mp -= MP);
    assert_eq!(elsewhere, [Violation::BadHit]);
}

#[test]
fn a_move_waits_its_cooldown_and_rests_like_any_skill() {
    let mut me = Me::fighting();
    me.then(1, &strode(FIELD, (94, 128)), |t| t.mp -= MP);
    // 스킬을 쓰고 0.7초를 쉰다.
    me.next(6, &[hit(ME, FOE, 12, NORMAL, 80)]);
    assert_eq!(me.kinds(), [Violation::TooSoon]);
    me.then(73, &strode((94, 128), (98, 128)), |t| t.mp -= MP);
    assert_eq!(me.kinds()[1..], [Violation::TooSoon], "재사용 대기 8초");
    me.then(80, &strode((98, 128), (94, 128)), |t| t.mp -= MP);
    assert_eq!(me.kinds().len(), 2, "8초 뒤에는 된다");

    let mut short = strode(FIELD, (94, 128));
    short[0] = ServerMsg::Cooldown {
        skill: STRIDE,
        ms: COOLDOWN_MS - 1000,
    };
    let found = judge(&short, |t| t.mp -= MP);
    assert_eq!(found, [Violation::BadCooldown], "재사용 은혜가 없다");
}

#[test]
fn another_weapons_move_is_not_mine() {
    // 축지는 카타나의 것이다.
    let mut msgs = strode(FIELD, (94, 128));
    for msg in &mut msgs {
        match msg {
            ServerMsg::Cooldown { skill, ms } => (*skill, *ms) = (83, 7000),
            ServerMsg::SkillFx { skill, .. } => *skill = 83,
            _ => {}
        }
    }
    assert_eq!(judge(&msgs, |t| t.mp -= MP), [Violation::WrongSkill]);
}

#[test]
fn a_move_treads_every_tile_on_its_way() {
    // 동양 나루터는 x 304부터다. 지나가며 들어서면 가 본 곳이 된다.
    let outside = (301, 120);
    let enter = |to, told: &[ServerMsg]| {
        let mut me = Me::at(outside, Truth::new(1));
        let msgs = [&strode(outside, to)[..], told].concat();
        me.then(1, &msgs, |t| t.mp -= MP);
        me.kinds()
    };
    let visited = [ServerMsg::Visited { zones: 0b11 }];
    assert_eq!(enter((305, 120), &visited), []);
    assert_eq!(enter((305, 120), &[]), [Violation::BadVisited]);
    assert_eq!(enter((303, 120), &visited), [Violation::BadVisited]);
    assert_eq!(enter((303, 120), &[]), [], "아직 문턱 앞이다");

    // 마을 안에서도 쓴다.
    let mut me = Me::at(TOWN, Truth::new(1));
    me.then(1, &strode(TOWN, (128, 132)), |t| t.mp -= MP);
    assert_eq!(me.kinds(), []);
}

#[test]
fn a_move_is_not_fighting() {
    // 5레벨부터 전념을 센다. 이동 스킬만 써서는 이번 구간의 무기가 정해지지 않는다.
    let cast = |told: Option<u16>| {
        let mut me = Me::at(FIELD, Truth::new(5));
        let focus = told.map(|band| ServerMsg::Focus {
            counts: vec![0; 9],
            band,
        });
        let msgs = [&strode(FIELD, (94, 128))[..], focus.as_slice()].concat();
        me.then(1, &msgs, |t| t.mp -= MP);
        me.kinds()
    };
    assert_eq!(cast(None), []);
    assert_eq!(cast(Some(1)), [Violation::BadFocus]);
}
