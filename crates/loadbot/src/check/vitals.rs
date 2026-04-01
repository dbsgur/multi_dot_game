//! 내 레벨, 경험치, 체력, 마력이 받은 메시지로 설명되는지.

use protocol::ServerMsg;

use crate::rules::{MAX_LEVEL, Rules, exp_need, floor, total_exp};

/// 1초에 저절로 회복하는 비율.
const REGEN: f64 = 0.02;
const REGEN_IN_TOWN: f64 = 0.10;
/// 죽을 때 잃는 경험치 비율.
const DEATH_LOSS: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnStats {
    pub level: u8,
    pub exp: u32,
    pub hp: u32,
    pub max_hp: u32,
    pub mp: u16,
    pub max_mp: u16,
    pub atk: u32,
    pub def: u16,
    pub gold: u32,
    pub hp_potion: u8,
    pub mp_potion: u8,
}

impl OwnStats {
    pub fn heard(msg: &ServerMsg) -> Option<Self> {
        let &ServerMsg::Stats {
            level,
            exp,
            hp,
            max_hp,
            mp,
            max_mp,
            atk,
            def,
            gold,
            hp_potion,
            mp_potion,
            ..
        } = msg
        else {
            return None;
        };
        Some(Self {
            level,
            exp,
            hp,
            max_hp,
            mp,
            max_mp,
            atk,
            def,
            gold,
            hp_potion,
            mp_potion,
        })
    }

    /// 남들에게 보여야 하는 체력(%). 살아 있으면 1 이상이다.
    pub fn hp_pct(&self) -> u8 {
        percent(self.hp, self.max_hp)
    }

    pub fn mp_pct(&self) -> u8 {
        percent(self.mp.into(), self.max_mp.into())
    }

    /// 레벨과 경험치가 있을 수 있는 값인지.
    pub fn progress_fits(&self, need: u32) -> bool {
        (1..=MAX_LEVEL).contains(&self.level)
            && need == exp_need(self.level)
            && (self.exp < need || self.level == MAX_LEVEL)
    }
}

/// 보이는 비율. 살아 있으면 1 이상이다.
pub fn percent(now: u32, max: u32) -> u8 {
    let percent = now * 100 / max.max(1);
    percent.clamp(u32::from(now > 0), 100) as u8
}

/// 내 체력을 바꾼 `Hit`.
#[derive(Debug, Clone, Copy)]
pub struct Blow {
    pub amount: u32,
    pub heals: bool,
    /// 내가 나를 회복시켰거나 깎았는지. 저절로 찬 것도 이렇게 온다.
    pub own: bool,
}

/// 프레임 하나에서 내 체력과 경험치가 바뀐 이유들.
#[derive(Debug, Default)]
pub struct Causes {
    pub blows: Vec<Blow>,
    pub exp: u32,
    pub level_up: Option<u8>,
    pub died: bool,
    pub revived: bool,
    /// 스킬에 쓴 마력.
    pub spent: u16,
    /// 쓴 스킬이 체력을 최대 체력의 이만큼으로 떨어뜨린다.
    pub hp_left: Option<f64>,
    /// 마신 체력 물약과 마력 물약.
    pub drank: [bool; 2],
    /// 낀 장비가 바뀐 뒤의 최대 체력과 마력.
    pub geared: Option<(u32, u16)>,
    /// 누군가 마력을 채워 주는 스킬을 썼거나 썼을 수 있다.
    pub mana: bool,
    /// 체력이 저절로 찰 수 있었는지.
    pub calm: bool,
    pub in_town: bool,
    /// 걸려 있는 매초 회복의 세기(%).
    pub regen: Option<u8>,
}

impl Causes {
    /// 가장 적을 때와 가장 많을 때를 함께 세어 `now`가 그 사이인지 본다.
    /// 무엇이 먼저였는지와 소수점 아래는 알 수 없는 것이 있다.
    pub fn explain_hp(
        &self,
        before: &OwnStats,
        now: &OwnStats,
        was_dead: bool,
        rules: &Rules,
    ) -> bool {
        if was_dead && !self.revived {
            return now.hp == 0;
        }
        if self.revived {
            return now.hp == now.max_hp;
        }
        let max = self.geared.map_or(before.max_hp, |(hp, _)| hp);
        let start = match self.geared {
            Some(_) => rescaled(before.hp, before.max_hp, max).max(1),
            None => before.hp,
        };
        let (mut low, mut high) = self.drink(0, start, max, rules);
        if self.calm {
            high = add(high, self.natural(max), max);
        }
        let steady = self.regen.map_or(0.0, |v| (f64::from(v) + 0.5) / 100.0);
        high = add(high, share(max, steady), max);
        let left = self.hp_left.map(|ratio| left_over(max, ratio));
        // 이미 그보다 적었으면 떨어뜨리지 않고 알리지도 않는다.
        let must_fall = left.is_some_and(|left| low > left);
        let falls = |blow: &Blow| blow.own && !blow.heals;
        if must_fall && !self.blows.iter().any(falls) {
            return false;
        }
        // 체력을 채운 것과 맞은 것 중 무엇이 먼저인지는 정해져 있지 않다.
        if self.level_up.is_some() && !self.died {
            (low, high) = (now.max_hp, now.max_hp);
        }
        // 물약과 장비로 찬 것도 회복으로 한 번 더 알려 줄 수 있다.
        let counted = self.drank[0] || self.geared.is_some() || self.level_up.is_some();
        for blow in &self.blows {
            if falls(blow) {
                let Some(left) = left else {
                    return false;
                };
                let filled = self.level_up.is_some();
                let from = blow.amount.saturating_add(left);
                if !filled && !(low..=high).contains(&from) {
                    return false;
                }
                // 레벨이 오른 것과 무엇이 먼저인지는 모른다.
                (low, high) = (left, if filled { high } else { left });
            } else if blow.heals {
                if !(counted && blow.own) {
                    low = add(low, blow.amount, now.max_hp);
                }
                high = add(high, blow.amount, now.max_hp);
            } else {
                low = low.saturating_sub(blow.amount);
                high = high.saturating_sub(blow.amount);
            }
        }
        if self.died {
            return now.hp == 0 && low == 0;
        }
        if self.level_up.is_some() {
            high = now.max_hp;
        }
        now.hp > 0 && (low..=high).contains(&now.hp)
    }

    pub fn explain_mp(
        &self,
        before: &OwnStats,
        now: &OwnStats,
        was_dead: bool,
        rules: &Rules,
    ) -> bool {
        if self.revived {
            return now.mp == now.max_mp;
        }
        if self.level_up.is_none() {
            return self.explain_kept_mp(before, now, rules);
        }
        // 쓰러져 있을 때 오른 레벨은 부활하면서 채운다. 이 틱에 쓰러졌으면 무엇이 먼저였는지 모른다.
        let least = now.max_mp.saturating_sub(self.spent);
        let filled = !was_dead && (least..=now.max_mp).contains(&now.mp);
        filled || (was_dead || self.died) && self.explain_kept_mp(before, now, rules)
    }

    /// 레벨이 올라 채워진 것이 아닐 때의 마력.
    fn explain_kept_mp(&self, before: &OwnStats, now: &OwnStats, rules: &Rules) -> bool {
        let max = self.geared.map_or(before.max_mp, |(_, mp)| mp).into();
        let start = match self.geared {
            Some(_) => rescaled(before.mp.into(), before.max_mp.into(), max),
            None => before.mp.into(),
        };
        let (low, high) = self.drink(1, start, max, rules);
        let high = add(high, self.natural(max), max);
        let low = low.saturating_sub(self.spent.into());
        let high = match self.mana {
            true => Some(now.max_mp.into()),
            false => high.checked_sub(self.spent.into()),
        };
        high.is_some_and(|high| (low..=high).contains(&now.mp.into()))
    }

    /// 물약(0은 체력, 1은 마력)을 마신 뒤의 범위.
    fn drink(&self, kind: usize, start: u32, max: u32, rules: &Rules) -> (u32, u32) {
        if !self.drank[kind] {
            return (start, start);
        }
        let filled = add(start, share(max, rules.shop.potion.heal_ratio).max(1), max);
        match self.geared {
            // 마신 것과 갈아입은 것 중 무엇이 먼저인지 모른다. 옛 최대치가 더 컸을 수도 있다.
            Some(_) => (start, max),
            None => (filled, filled),
        }
    }

    /// 1초에 한 번 저절로 차는 양. 지난번에 남은 소수점까지 더해질 수 있다.
    fn natural(&self, max: u32) -> u32 {
        let rate = if self.in_town { REGEN_IN_TOWN } else { REGEN };
        share(max, rate) + 1
    }

    pub fn explain_progress(&self, before: &OwnStats, now: &OwnStats) -> bool {
        let level_told = match self.level_up {
            Some(level) => level == now.level && now.level > before.level,
            None => now.level == before.level,
        };
        // 최고 레벨에서는 경험치가 더 쌓이지 않는다.
        if !level_told || now.level >= MAX_LEVEL {
            return level_told;
        }
        let earned = total_exp(before.level, before.exp) + self.exp;
        let now_total = total_exp(now.level, now.exp);
        if !self.died {
            return now_total == earned;
        }
        // 같은 틱에 받은 보상까지 깎였는지와 소수점을 어떻게 버렸는지는 정해져 있지 않다.
        let most = (f64::from(before.exp + self.exp) * DEATH_LOSS).ceil() as u32;
        let least = match self.level_up {
            Some(_) => 0,
            None => (f64::from(before.exp) * DEATH_LOSS).floor() as u32,
        };
        (earned.saturating_sub(most)..=earned - least).contains(&now_total)
    }
}

/// 체력을 `ratio`만큼만 남길 때 남는 체력. 이것으로 쓰러지지는 않는다.
pub fn left_over(max: u32, ratio: f64) -> u32 {
    share(max, ratio).max(1)
}

/// 최대치가 바뀌어도 비율을 지킨다(내림).
fn rescaled(now: u32, old_max: u32, new_max: u32) -> u32 {
    (u64::from(now) * u64::from(new_max) / u64::from(old_max).max(1)) as u32
}

fn share(max: u32, ratio: f64) -> u32 {
    floor(f64::from(max) * ratio)
}

fn add(now: u32, more: u32, max: u32) -> u32 {
    now.saturating_add(more).min(max)
}
