//! 보이는 사람이나 몬스터 하나에 대해 아는 것.

use super::Violation;
use super::effects::Effects;
use super::rhythm::Rhythm;
use crate::map::Pos;
use crate::rules::{MonsterKind, TICK_MS};

/// 보이는 자리는 이만큼(ms) 걸을 거리까지 실제보다 뒤처질 수 있다. 네트워크 탓이다.
const LATE_MS: u16 = 2400;
const MONSTER_DRIFT: u8 = 8;
/// 늦게 온 요청이라 이만큼(ms)은 앞당겨 걸을 수 있다.
const EARLY_MS: i64 = 300;

pub struct Person {
    pub level: u8,
    /// 환생한 횟수.
    pub rebirths: u16,
    /// 한 칸 가는 시간.
    pub step_ms: u16,
    pub name: String,
    /// 손에 든 무기의 item id.
    pub item: u8,
    /// 그 무기의 강화 수치.
    pub plus: u16,
    /// 낀 갑옷과 장신구의 item id. 없으면 0.
    pub dress: (u8, u8),
    pub look: u32,
    pub rhythm: Rhythm,
}

pub struct Beast<'a> {
    pub kind: Option<&'a MonsterKind>,
    /// 피해량을 빼 가며 센 체력. 다친 채로 나타났거나 보스면 모른다.
    pub hp: Option<u32>,
    /// 다음 공격까지 기다려야 하는 때.
    pub attack_from: u32,
}

pub enum Body<'a> {
    Player(Person),
    Monster(Beast<'a>),
}

impl Body<'_> {
    pub fn is_player(&self) -> bool {
        matches!(self, Self::Player(_))
    }

    /// 한 칸을 걷는 데 걸리는 시간과 앞당겨 걸을 수 있는 시간(ms).
    fn pace(&self) -> (i64, i64) {
        match self {
            Self::Player(person) => (person.step_ms.into(), EARLY_MS),
            Self::Monster(beast) => (beast.kind.map_or(0, |k| ms(k.move_ticks)), 0),
        }
    }

    /// 한 틱에 걷는 칸 수의 끝. 한 칸이 한 틱보다 짧은 사람만 두 칸을 간다.
    pub fn strides(&self) -> u8 {
        match self {
            Self::Player(person) if u32::from(person.step_ms) < TICK_MS => 2,
            _ => 1,
        }
    }

    /// 데이터그램으로 받은 자리가 실제와 이만큼(칸)까지 다를 수 있다.
    pub fn drift(&self) -> u8 {
        match self {
            Self::Player(person) => LATE_MS.div_ceil(person.step_ms.max(1)).min(32) as u8,
            Self::Monster(_) => MONSTER_DRIFT,
        }
    }
}

pub struct Seen<'a> {
    pub since: u32,
    pub at: Pos,
    /// `at`을 알려 준 tick.
    pub moved: u32,
    /// 마지막 걸음을 아무리 빨라도 이때(ms)부터 디딜 수 있었다.
    earliest: i64,
    /// 걷지 않고 자리가 바뀐 마지막 tick.
    pub teleported: u32,
    /// 환생해서 걸음이 빨라졌을 수 있는 마지막 tick.
    pub reborn: u32,
    pub hp_pct: u8,
    /// 레벨, 체력, 무기, 낀 장비, 겉모습, 생사가 마지막으로 바뀐 tick.
    pub changed: u32,
    /// 쓰러진 tick. 살아 있으면 `None`.
    pub fallen: Option<u32>,
    pub effects: Effects,
    pub body: Body<'a>,
}

impl<'a> Seen<'a> {
    pub fn new(tick: u32, at: Pos, hp_pct: u8, fallen: Option<u32>, body: Body<'a>) -> Self {
        Self {
            since: tick,
            at,
            moved: tick,
            earliest: ms(tick) - body.pace().0,
            teleported: 0,
            reborn: 0,
            hp_pct,
            changed: tick,
            fallen,
            effects: Effects::default(),
            body,
        }
    }

    /// 걷지 않고 `at`에 나타났다. 쓰러져 있다가 부활한 것이면 `true`.
    pub fn appear(&mut self, tick: u32, at: Pos) -> bool {
        self.teleported = tick;
        // 부활한 뒤의 걸음이 데이터그램으로 먼저 와 있을 수 있다.
        if tick >= self.moved {
            (self.at, self.moved) = (at, tick);
            self.earliest = ms(tick) - self.body.pace().0;
        }
        let revived = self.fallen.take().is_some();
        if revived {
            (self.hp_pct, self.changed) = (100, tick);
        }
        revived
    }

    /// `to`로 걸어갔다. 그럴 수 없었으면 그 이유. `lossy`는 이동이 사라질 수 있는지.
    pub fn walk(&mut self, tick: u32, to: Pos, lossy: bool) -> Option<Violation> {
        let steps = i64::from(self.at.0.abs_diff(to.0)) + i64::from(self.at.1.abs_diff(to.1));
        let too_fast = steps > 0 && {
            let (pace, slack) = self.body.pace();
            // 앞선 걸음 뒤로 한 칸마다 `pace`가 지나야 하고, 첫 칸은 `moved`보다 나중이다.
            let after_last = self.earliest + steps * pace;
            let after_seen = ms(self.moved + 1) + (steps - 1) * pace;
            self.earliest = after_last.max(after_seen);
            // 아무리 몰아 와도 한 틱에 걷는 칸 수는 정해져 있다.
            let passed = i64::from(tick - self.moved).max(1) * i64::from(self.body.strides());
            self.earliest > ms(tick) + slack || steps > passed
        };
        let is_held = |at: u32| match self.fallen {
            Some(fell) => fell < at,
            None => self.effects.is_rooted(at),
        };
        // 데이터그램이 사라졌으면 묶이기 전에 간 자리를 이제야 알게 되는 것일 수 있다.
        let held = is_held(tick) && (!lossy || is_held(self.moved));
        (self.at, self.moved) = (to, tick);
        if steps > 0 && held {
            Some(Violation::HeldMove)
        } else if too_fast {
            self.earliest = ms(tick);
            Some(Violation::ImpossibleMove)
        } else {
            None
        }
    }
}

fn ms(ticks: u32) -> i64 {
    i64::from(ticks) * i64::from(TICK_MS)
}
