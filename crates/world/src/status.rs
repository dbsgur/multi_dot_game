use protocol::ServerMsg;

use crate::data::skill::EffectKind::{self, *};
use crate::data::{ceil, floor};
use crate::{TICK_MS, TICKS_PER_SEC};

/// 걸려 있는 효과 하나.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lasting {
    pub kind: EffectKind,
    /// 적용되는 비율. 기절처럼 세기가 없는 것은 0.
    pub value: f64,
    /// 지속 피해는 1초마다 깎는 체력, 비는 1초마다 때리는 힘, 보호막은 아직 막을 수 있는 피해.
    /// 나머지는 0.
    pub amount: u32,
    /// 건 사람의 번호. 이미 나간 사람일 수 있다.
    pub by: u16,
    /// 이 틱이 되면 끝난다.
    pub until: u32,
    /// 1초마다 일어나는 효과가 다음에 일어날 틱.
    pub next_at: u32,
    /// 비를 부른 무기의 종류. 때리는 동안 다른 무기를 들 수 있다. 나머지는 0.
    pub weapon: u8,
}

impl Lasting {
    pub fn new(kind: EffectKind, value: f64, amount: u32, by: u16, now: u32, ticks: u32) -> Self {
        let repeats = kind.is_over_time() || matches!(kind, Regen | Rain);
        Self {
            kind,
            value,
            amount,
            by,
            until: now + ticks,
            next_at: match repeats {
                true => now + TICKS_PER_SEC,
                false => u32::MAX,
            },
            weapon: 0,
        }
    }

    /// 같은 효과끼리 견주는 세기. 비율이 같아도 건 사람의 공격력과 남은 보호막에 따라 다르다.
    fn strength(&self) -> f64 {
        match self.kind {
            Burn | Bleed | Poison | Shield => f64::from(self.amount),
            _ => self.value,
        }
    }

    /// `target`에게 이 효과가 걸려 있다고 알리는 말.
    fn msg(&self, target: u16, now: u32) -> ServerMsg {
        let left = u64::from(self.until - now) * TICK_MS;
        ServerMsg::Status {
            id: target,
            status: status_of(self.kind),
            value: (self.value * 100.0).round().min(255.0) as u8,
            ms: left.min(u16::MAX.into()) as u16,
            src: self.by,
        }
    }
}

fn status_of(kind: EffectKind) -> u8 {
    kind.status().expect("only lasting effects are kept")
}

/// `target`에게 걸린 `kind`가 시간이 다 되기 전에 풀렸다고 알리는 말.
pub(crate) fn ended(target: u16, kind: EffectKind) -> ServerMsg {
    ServerMsg::Status {
        id: target,
        status: status_of(kind),
        value: 0,
        ms: 0,
        src: 0,
    }
}

/// 사람이나 몬스터 하나에게 걸려 있는 효과들. 종류마다 하나뿐이다.
/// 다 된 것은 틱마다 [`Self::advance`]가 지우므로 들어 있으면 아직 걸려 있는 것이다.
#[derive(Default)]
pub(crate) struct Statuses(Vec<Lasting>);

impl Statuses {
    /// 더 센 것이 남고, 세기가 같으면 시간만 늘어난다. 도발은 언제나 마지막 것이 이긴다.
    /// 달라진 것이 있으면 `target`을 보는 사람들에게 알릴 말을 돌려준다.
    pub fn put(&mut self, new: Lasting, target: u16, now: u32) -> Option<ServerMsg> {
        let kept = match self.0.iter_mut().find(|old| old.kind == new.kind) {
            None => {
                self.0.push(new);
                new
            }
            Some(old) if new.kind == Taunt || new.strength() > old.strength() => {
                *old = new;
                new
            }
            Some(old) if new.strength() == old.strength() && new.until > old.until => {
                old.until = new.until;
                *old
            }
            Some(_) => return None,
        };
        Some(kept.msg(target, now))
    }

    /// 한 틱이 지났다. 지금 일어날 지속 피해와 지속 회복, 비를 돌려주고 시간이 다 된 것을 지운다.
    pub fn advance(&mut self, now: u32) -> Vec<Lasting> {
        let mut due = Vec::new();
        for effect in &mut self.0 {
            // 비는 부른 순간에 처음 때리므로 그치는 틱에는 때리지 않는다.
            let stopped = effect.kind == Rain && effect.until <= now;
            if effect.next_at <= now && !stopped {
                effect.next_at += TICKS_PER_SEC;
                due.push(*effect);
            }
        }
        self.0.retain(|effect| effect.until > now);
        due
    }

    /// 걸려 있었으면 `true`.
    pub fn remove(&mut self, kind: EffectKind) -> bool {
        let before = self.0.len();
        self.0.retain(|effect| effect.kind != kind);
        self.0.len() < before
    }

    /// 모두 풀고 무엇이 걸려 있었는지 돌려준다.
    pub fn clear(&mut self) -> Vec<EffectKind> {
        self.0.drain(..).map(|effect| effect.kind).collect()
    }

    /// `by`가 나갔다. 건 사람이 있어야 하는 도발과 지속 피해를 풀고 무엇이 풀렸는지 돌려준다.
    pub fn forget(&mut self, by: u16) -> Vec<EffectKind> {
        let gone = self.0.extract_if(.., |effect| {
            effect.by == by && (effect.kind == Taunt || effect.kind.is_over_time())
        });
        gone.map(|effect| effect.kind).collect()
    }

    /// 막 보게 된 사람에게 알려 줄, 걸려 있는 모든 효과.
    pub fn msgs(&self, target: u16, now: u32) -> impl Iterator<Item = ServerMsg> {
        self.0.iter().map(move |effect| effect.msg(target, now))
    }

    pub fn has(&self, kind: EffectKind) -> bool {
        self.0.iter().any(|effect| effect.kind == kind)
    }

    /// 걸려 있지 않으면 0.
    fn value(&self, kind: EffectKind) -> f64 {
        let found = self.0.iter().find(|effect| effect.kind == kind);
        found.map_or(0.0, |effect| effect.value)
    }

    /// 기절하거나 얼어서 아무것도 못 하는지.
    pub fn is_helpless(&self) -> bool {
        self.has(Stun) || self.has(Freeze)
    }

    /// 도발한 사람의 번호.
    pub fn taunter(&self) -> Option<u16> {
        let taunt = self.0.iter().find(|effect| effect.kind == Taunt);
        taunt.map(|effect| effect.by)
    }

    pub fn atk(&self, base: u32) -> u32 {
        scaled(base, 1.0 + self.value(AtkUp) - self.value(AtkDown))
    }

    pub fn def(&self, base: u16) -> u16 {
        let def = scaled(base.into(), 1.0 + self.value(DefUp) - self.value(DefDown));
        def.min(u16::MAX.into()) as u16
    }

    /// 기본 공격 간격.
    pub fn attack_ticks(&self, ticks: u32) -> u32 {
        ceil(f64::from(ticks) * (1.0 - self.value(Haste)))
    }

    /// 한 걸음에 걸리는 틱 수.
    pub fn step_ticks(&self, ticks: u32) -> u32 {
        ceil(f64::from(ticks) / (1.0 - self.value(Slow)))
    }

    /// 받는 피해를 줄인다.
    pub fn soften(&self, damage: u32) -> u32 {
        ceil(f64::from(damage) * (1.0 - self.value(Reduce)))
    }

    /// 받은 피해 가운데 때린 쪽에게 돌려줄 것.
    pub fn returned(&self, damage: u32) -> u32 {
        floor(f64::from(damage) * self.value(Reflect))
    }

    /// 보호막이 피해를 대신 받는다. 막은 피해와, 이번에 보호막이 깨졌는지를 돌려준다.
    pub fn absorb(&mut self, damage: u32) -> (u32, bool) {
        let Some(at) = self.0.iter().position(|effect| effect.kind == Shield) else {
            return (0, false);
        };
        let left = &mut self.0[at].amount;
        let blocked = (*left).min(damage);
        *left -= blocked;
        let broke = *left == 0;
        if broke {
            self.0.remove(at);
        }
        (blocked, broke)
    }
}

fn scaled(base: u32, ratio: f64) -> u32 {
    floor(f64::from(base) * ratio)
}

#[cfg(test)]
mod tests;
