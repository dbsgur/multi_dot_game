use protocol::hit_kind::*;
use protocol::{ItemStack, reject, slot, status};

use super::*;
use crate::check::testing::{ME, death, hit, monster_at, put, skill_fx, teleport, welcome};
use crate::rules::tests::RULES;
use crate::rules::{HP_POTION, SWAP, exp_need};

mod combat;
mod vitals;

const FIELD: Pos = (90, 128);
const TOWN: Pos = (128, 128);
/// 나무 언월도. 이것만 든 1레벨은 체력 61, 마력 34, 공격력 14, 방어력 1이다.
const GLAIVE: u8 = 1;
/// 체력 67, 공격력 6, 방어력 2인 몬스터. 경험치 11, 골드 2~4를 준다.
const FOE: u16 = 9;

/// 봇 하나와 서버가 알고 있을 값.
#[derive(Clone)]
struct Truth {
    level: u8,
    exp: u32,
    hp: u16,
    mp: u16,
    gold: u32,
    potions: [u8; 2],
    items: Vec<ItemStack>,
}

impl Truth {
    fn new(level: u8) -> Self {
        let hand = ItemStack {
            uid: 1,
            item: GLAIVE,
            plus: 0,
            slot: slot::MAIN,
        };
        let mut truth = Self {
            level,
            exp: 0,
            hp: 0,
            mp: 0,
            gold: 0,
            potions: [0; 2],
            items: vec![hand],
        };
        let ability = RULES.ability(level, &truth.items).unwrap();
        (truth.hp, truth.mp) = (ability.max_hp, ability.max_mp);
        truth
    }

    fn stats(&self) -> ServerMsg {
        let ability = RULES.ability(self.level, &self.items).unwrap();
        ServerMsg::Stats {
            level: self.level,
            exp: self.exp,
            exp_need: exp_need(self.level),
            hp: self.hp,
            max_hp: ability.max_hp,
            mp: self.mp,
            max_mp: ability.max_mp,
            atk: ability.atk,
            def: ability.def,
            gold: self.gold,
            hp_potion: self.potions[0],
            mp_potion: self.potions[1],
        }
    }

    fn list(&self) -> ServerMsg {
        ServerMsg::Inventory {
            items: self.items.clone(),
        }
    }
}

struct Me {
    own: Own<'static>,
    view: View<'static>,
    truth: Truth,
    found: Findings,
    tick: u32,
}

impl Me {
    fn at(at: Pos, truth: Truth) -> Self {
        Self::greeted(at, &truth.stats(), truth.clone())
    }

    /// 접속하자마자 `stats`를 받은 봇.
    fn greeted(at: Pos, stats: &ServerMsg, truth: Truth) -> Self {
        let mut me = Self {
            own: Own::new(&RULES),
            view: View::new(&RULES, false),
            truth,
            found: Findings::default(),
            tick: 0,
        };
        let greeting = [
            welcome(at),
            stats.clone(),
            me.truth.list(),
            ServerMsg::Focus {
                counts: vec![0; 9],
                band: 0,
            },
            ServerMsg::Blocked { names: Vec::new() },
        ];
        me.next(1, &greeting);
        me
    }

    /// 맞은 지 얼마 되지 않아 저절로 회복하지 않는, 체력 51에 경험치 10인 1레벨.
    /// 바로 옆에 몬스터가 있다.
    fn fighting() -> Self {
        let mut me = Self::at(FIELD, Truth::new(1));
        me.truth.exp = 10;
        me = Self::at(FIELD, me.truth);
        me.truth.hp -= 10;
        let blow = hit(8, ME, 10, NORMAL, 83);
        let stats = me.truth.stats();
        me.next(1, &[blow, stats]);
        me.next(1, &[monster_at(FOE, (91, 128), 100)]);
        assert_eq!(me.kinds(), []);
        me
    }

    fn next(&mut self, ticks: u32, msgs: &[ServerMsg]) {
        self.tick += ticks;
        self.own.frame(self.tick, msgs, &self.view, &mut self.found);
        self.view
            .reliable(self.tick, msgs, &mut Findings::default());
    }

    /// `msgs` 뒤에 `change`로 바뀐 내 값이 온다.
    fn then(&mut self, ticks: u32, msgs: &[ServerMsg], change: impl FnOnce(&mut Truth)) {
        change(&mut self.truth);
        self.next(ticks, &[msgs, &[self.truth.stats()]].concat());
    }

    fn kinds(&self) -> Vec<Violation> {
        self.found.kinds()
    }
}

/// 싸우는 중에 이런 일이 일어나고 내 값이 이렇게 바뀌면 무엇이 잘못됐다고 하는지.
fn judge(msgs: &[ServerMsg], change: impl FnOnce(&mut Truth)) -> Vec<Violation> {
    let mut me = Me::fighting();
    me.then(1, msgs, change);
    me.kinds()
}

fn reward(exp: u32, gold: u32) -> ServerMsg {
    ServerMsg::Reward {
        exp,
        gold,
        help: false,
    }
}

fn accepted(skill: u8) -> [ServerMsg; 2] {
    let ms = RULES.skill(skill).unwrap().cooldown_ms;
    [ServerMsg::Cooldown { skill, ms }, skill_fx(ME, skill)]
}

#[test]
fn the_first_frame_starts_with_everything_the_screen_needs() {
    let truth = Truth::new(1);
    let focus = ServerMsg::Focus {
        counts: vec![0; 9],
        band: 0,
    };
    let blocked = ServerMsg::Blocked { names: Vec::new() };
    let good = [welcome(FIELD), truth.stats(), truth.list(), focus, blocked];
    let judge = |frames: &[&[ServerMsg]]| {
        let mut own = Own::new(&RULES);
        let mut out = Findings::default();
        for (msgs, tick) in frames.iter().zip(1..) {
            own.frame(tick, msgs, &View::new(&RULES, false), &mut out);
        }
        out.kinds()
    };
    assert_eq!(judge(&[&good]), []);
    let order = [Violation::WelcomeOrder];
    assert_eq!(judge(&[&good[..4]]), order);
    assert_eq!(judge(&[&good[1..]]).first(), order.first());
    assert_eq!(judge(&[&good, &good]), order, "두 번 옴");
    let kick = ServerMsg::Kick {
        reason: 1,
        text: String::new(),
    };
    assert_eq!(judge(&[&[kick]]), []);
}

#[test]
fn numbers_follow_level_and_gear() {
    let mut truth = Truth::new(5);
    truth.exp = 100;
    let first = |stats: &ServerMsg| Me::greeted(FIELD, stats, truth.clone()).kinds();
    let changed = |change: fn(&mut Truth)| {
        let mut wrong = truth.clone();
        change(&mut wrong);
        first(&wrong.stats())
    };
    assert_eq!(changed(|_| {}), []);
    let wrong = [Violation::BadStats];
    assert_eq!(changed(|t| t.exp = 500), wrong);
    assert_eq!(changed(|t| t.hp += 1), wrong);
    assert_eq!(changed(|t| t.mp += 1), wrong);
    assert_eq!(changed(|t| t.level = 4), wrong);
    assert_eq!(changed(|t| t.items[0].item = 7), wrong, "카타나의 능력치");
    assert_eq!(changed(|t| t.potions[1] = 100), wrong);

    // 버프가 없는데 공격력이 오른다.
    let mut me = Me::at(FIELD, truth.clone());
    let mut stats = me.truth.stats();
    if let ServerMsg::Stats { atk, .. } = &mut stats {
        *atk += 1;
    }
    me.next(1, &[stats]);
    assert_eq!(me.kinds(), wrong);
}

#[test]
fn some_rejections_can_never_be_right() {
    let refused = |code| judge(&[ServerMsg::Reject { code }], |_| {});
    for code in [reject::OUT_OF_RANGE, reject::COOLDOWN, reject::ALREADY_FULL] {
        assert_eq!(refused(code), []);
    }
    let wrong = [Violation::UnexpectedReject];
    for code in [
        reject::SKILL_LOCKED,
        reject::NO_POTION,
        reject::NO_SPARE,
        reject::NOT_ENOUGH_GOLD,
        reject::MUTED,
    ] {
        assert_eq!(refused(code), wrong, "{code}");
    }
}

#[test]
fn a_deal_may_be_refused_only_for_a_reason() {
    let refused = |me: &mut Me, code| {
        me.own.asked(&ClientMsg::Unequip { uid: 1 });
        me.next(1, &[ServerMsg::Reject { code }]);
        me.found.drain().map(|found| found.kind).collect::<Vec<_>>()
    };
    let wrong = [Violation::UnexpectedReject];
    let mut calm = Me::at(TOWN, Truth::new(1));
    assert_eq!(refused(&mut calm, reject::IN_COMBAT), wrong);
    assert_eq!(refused(&mut calm, reject::OUT_OF_RANGE), wrong);
    assert_eq!(refused(&mut calm, reject::NOT_FOUND), wrong);
    assert_eq!(refused(&mut calm, reject::INVENTORY_FULL), wrong);
    assert_eq!(refused(&mut Me::fighting(), reject::IN_COMBAT), []);
    assert_eq!(refused(&mut Me::fighting(), reject::OUT_OF_RANGE), []);
}

#[test]
fn the_boss_pays_those_who_fought_long_enough_with_gear() {
    let points = |points| ServerMsg::BossPoints { points, need: 6 };
    let raid = |upto: u8, loot: bool| {
        let mut me = Me::at(FIELD, Truth::new(20));
        for point in 1..=upto {
            me.next(60, &[points(point)]);
        }
        assert_eq!(me.kinds(), []);
        let mut msgs = vec![reward(2000, 2000)];
        if loot {
            let found = ItemStack {
                uid: 2,
                item: 3,
                plus: 0,
                slot: slot::BAG,
            };
            me.truth.items.push(found);
            msgs.extend([me.truth.list(), ServerMsg::Loot { uid: 2, item: 3 }]);
        }
        me.then(1, &msgs, |t| (t.exp, t.gold) = (2000, 2000));
        me.kinds()
    };
    assert_eq!(raid(6, true), []);
    assert_eq!(raid(5, true), [Violation::BadBoss]);
    assert_eq!(raid(6, false), [Violation::BadBoss]);

    let mut me = Me::at(FIELD, Truth::new(20));
    me.next(1, &[points(2)]);
    me.next(1, &[points(0)]);
    me.next(1, &[ServerMsg::BossPoints { points: 1, need: 5 }]);
    assert_eq!(me.kinds(), [Violation::BadBoss; 2]);
}
