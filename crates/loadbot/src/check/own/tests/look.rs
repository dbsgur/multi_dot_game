//! 내가 청한 겉모습.

use super::*;

const WRONG: [Violation; 1] = [Violation::BadLook];
const ELF: u32 = 0b001;
const ORC: u32 = 0b010;
/// 목록에 없는 넷째 인종.
const NOBODY: u32 = 0b011;

fn looks(look: u32) -> ServerMsg {
    ServerMsg::Look { id: ME, look }
}

fn refused(code: u8) -> ServerMsg {
    ServerMsg::Reject { code }
}

fn ask(me: &mut Me, look: u32) {
    me.own.asked(&ClientMsg::Look { look });
}

/// `look`으로 바꿔 달라고 하고 `ticks` 뒤에 `msgs`가 왔을 때 나온 위반과 아직 답을 기다리는지.
fn told(me: &mut Me, look: u32, ticks: u32, msgs: &[ServerMsg]) -> (Vec<Violation>, bool) {
    ask(me, look);
    me.next(ticks, msgs);
    let kinds = me.found.drain().map(|found| found.kind).collect();
    (kinds, me.own.is_waiting())
}

fn me() -> Me {
    Me::at(FIELD, Truth::new(1))
}

#[test]
fn the_look_i_was_made_with_is_the_one_i_arrive_in() {
    let arrive = |made, told: u32| {
        let mut own = Own::new(&RULES).made_with(made);
        let mut out = Findings::default();
        let truth = Truth::new(1);
        let mut greeting = vec![
            welcome(TOWN),
            truth.stats(),
            truth.list(),
            ServerMsg::Focus {
                counts: vec![0; 9],
                band: 0,
            },
            truth.boons.msg(),
            ServerMsg::Blocked { names: Vec::new() },
            ServerMsg::Visited { zones: 1 },
        ];
        if let ServerMsg::Welcome { look, .. } = &mut greeting[0] {
            *look = told;
        }
        own.frame(1, &greeting, &View::new(&RULES, false), &mut out);
        (out.kinds(), own.look())
    };
    assert_eq!(arrive(0, 0), (vec![], 0));
    assert_eq!(arrive(ORC, ORC), (vec![], ORC));
    assert_eq!(arrive(ORC, 0), (WRONG.to_vec(), 0), "고른 것을 잊었다");
    assert_eq!(arrive(NOBODY, NOBODY).0, WRONG, "없는 것으로는 못 만든다");
}

#[test]
fn a_new_look_comes_back_as_asked_and_the_same_one_brings_nothing() {
    let mut me = me();
    assert_eq!(told(&mut me, ELF, 1, &[]), (vec![], true), "아직이다");
    me.next(1, &[looks(ELF)]);
    assert_eq!((me.kinds(), me.own.is_waiting()), (vec![], false));
    assert_eq!((me.own.look(), me.own.looked()), (ELF, Some(3)));
    assert_eq!(
        told(&mut me, ELF, 1, &[]),
        (vec![], false),
        "이미 그 모습이다"
    );

    assert_eq!(told(&mut self::me(), ELF, 1, &[looks(ORC)]).0, WRONG);
    assert_eq!(
        told(&mut self::me(), 0, 1, &[looks(0)]).0,
        WRONG,
        "그대로인데 알림"
    );
    let mut idle = self::me();
    idle.next(1, &[looks(ELF)]);
    assert_eq!(idle.kinds(), WRONG, "청한 적이 없다");
    assert_eq!(idle.own.look(), ELF, "그래도 서버를 따라간다");
}

#[test]
fn a_look_changes_once_a_second_and_one_nobody_has_is_never_worn() {
    let changed = || {
        let mut me = me();
        assert_eq!(told(&mut me, ELF, 1, &[looks(ELF)]), (vec![], false));
        me
    };
    let cooldown = [refused(reject::COOLDOWN)];
    assert_eq!(told(&mut changed(), ORC, 9, &cooldown), (vec![], false));
    assert_eq!(
        told(&mut changed(), ORC, 10, &[looks(ORC)]),
        (vec![], false)
    );
    assert_eq!(
        told(&mut changed(), ORC, 9, &[looks(ORC)]).0,
        WRONG,
        "너무 이르다"
    );
    // 될 것을 거절하면 바뀌었다는 소식을 끝내 받지 못한다.
    assert_eq!(told(&mut changed(), ORC, 10, &cooldown), (vec![], true));
    // 같은 것은 막 바꾼 뒤에도 거절하지 않는다.
    let again = told(&mut changed(), ELF, 1, &cooldown);
    assert_eq!(again, (vec![], false), "다른 요청의 거절일 수 있다");

    let unknown = [refused(reject::NOT_FOUND)];
    for look in [NOBODY, 1 << 18, u32::MAX] {
        assert_eq!(told(&mut me(), look, 1, &unknown), (vec![], false));
        assert_eq!(told(&mut changed(), look, 1, &unknown), (vec![], false));
        assert_eq!(told(&mut me(), look, 1, &[looks(look)]).0, WRONG);
    }
}

#[test]
fn answers_are_matched_in_the_order_the_requests_were_sent() {
    let mut me = me();
    ask(&mut me, ELF);
    ask(&mut me, ORC);
    ask(&mut me, NOBODY);
    ask(&mut me, ELF);
    let answers = [
        looks(ELF),
        refused(reject::COOLDOWN),
        refused(reject::NOT_FOUND),
    ];
    me.next(1, &answers);
    assert_eq!((me.kinds(), me.own.is_waiting()), (vec![], false));
    assert_eq!(me.own.look(), ELF);

    // 답이 두 프레임에 나뉘어 와도 된다.
    let mut me = self::me();
    ask(&mut me, ELF);
    ask(&mut me, ORC);
    me.next(1, &[looks(ELF)]);
    assert!(me.own.is_waiting());
    me.next(1, &[refused(reject::COOLDOWN)]);
    assert_eq!((me.kinds(), me.own.is_waiting()), (vec![], false));
}

#[test]
fn the_dead_keep_their_look() {
    let mut me = me();
    ask(&mut me, ELF);
    let fatal = hit(8, ME, 99, NORMAL, 0);
    me.then(1, &[fatal, death(ME)], |t| t.hp = 0);
    assert!(!me.own.is_waiting(), "답이 오지 않는다");
    ask(&mut me, ELF);
    assert!(!me.own.is_waiting());
    me.next(1, &[]);
    assert_eq!(me.kinds(), []);
    me.next(1, &[looks(ELF)]);
    assert_eq!(me.kinds(), WRONG);
    me.next(1, &[refused(reject::COOLDOWN)]);
    assert_eq!(me.kinds(), [WRONG[0], Violation::UnexpectedReject]);
}

#[tokio::test(start_paused = true)]
async fn a_look_without_an_answer_is_given_up() {
    let mut me = me();
    ask(&mut me, ELF);
    assert_eq!(me.own.give_up_waiting(Instant::now()), None);
    tokio::time::advance(std::time::Duration::from_secs(1)).await;
    let given_up = me.own.give_up_waiting(Instant::now());
    assert_eq!(given_up.as_deref(), Some("Look 0x1"));
    assert!(!me.own.is_waiting());
}

/// 무명옷과 누빔옷.
const ROBE: u8 = 55;
const QUILTED: u8 = 56;

fn worn(armor: u8, accessory: u8) -> ServerMsg {
    ServerMsg::Gear {
        id: ME,
        armor,
        accessory,
    }
}

/// 무명옷을 `slot`에 가진, 마을에 선 사람.
fn with_robe(slot: u8) -> Me {
    let mut truth = Truth::new(1);
    truth.items.push(ItemStack {
        uid: 2,
        item: ROBE,
        plus: 0,
        slot,
    });
    let ability = truth.ability();
    (truth.hp, truth.mp) = (ability.max_hp, ability.max_mp);
    Me::at(TOWN, truth)
}

/// 가방의 무명옷을 입는다. `news`는 가방과 능력치 앞에 온 것이다.
fn put_on(news: &[ServerMsg]) -> (Vec<Violation>, (u8, u8)) {
    let mut me = with_robe(slot::BAG);
    me.own.asked(&ClientMsg::Equip {
        uid: 2,
        slot: slot::ARMOR,
    });
    me.truth.items[1].slot = slot::ARMOR;
    let ability = me.truth.ability();
    (me.truth.hp, me.truth.mp) = (ability.max_hp, ability.max_mp);
    let answer = [news, &[me.truth.list(), me.truth.stats()]].concat();
    me.next(1, &answer);
    (me.kinds(), me.own.dress())
}

#[test]
fn what_i_wear_is_told_to_me_too_whenever_it_changes_and_only_then() {
    let mut me = with_robe(slot::ARMOR);
    assert_eq!((me.kinds(), me.own.dress()), (vec![], (ROBE, 0)));
    assert_eq!(me.own.dressed(), None, "접속한 뒤로 그대로다");
    me.next(1, &[worn(ROBE, 0)]);
    let wrong = [Violation::WrongDress];
    assert_eq!(me.kinds(), wrong, "그대로인데 알림");

    assert_eq!(put_on(&[worn(ROBE, 0)]), (vec![], (ROBE, 0)));
    assert_eq!(put_on(&[]).0, wrong, "알리지 않음");
    assert_eq!(put_on(&[worn(QUILTED, 0)]).0, wrong, "가방과 다름");
    assert_eq!(put_on(&[worn(0, ROBE)]).0, wrong, "다른 칸");
    // 한 틱에 여러 번 바뀌었으면 차례로 알리고 마지막 것이 가방과 같다.
    assert_eq!(put_on(&[worn(QUILTED, 0), worn(ROBE, 0)]).0, []);
    assert_eq!(put_on(&[worn(ROBE, 0), worn(ROBE, 0)]).0, wrong);

    let mut me = with_robe(slot::BAG);
    me.next(1, &[worn(ROBE, 0)]);
    assert_eq!(me.kinds(), wrong, "입지 않았다");
}
