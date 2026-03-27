use std::collections::BTreeMap;

use crate::data::monster::Boss;

/// 보스 체력의 끝. 이만큼까지는 체력의 비율을 지키는 계산이 `u64`를 넘지 않는다.
const MOST_HP: u32 = u32::MAX / 2;

/// 보스와 싸운 사람들. 이름([`crate::entry::name_key`])으로 기억해서 죽거나 다시 접속해도 이어진다.
/// 보상을 줄 때 난수를 쓰므로 언제나 같은 순서로 꺼내야 한다.
#[derive(Default)]
pub(super) struct Fighters {
    by_name: BTreeMap<String, Fighter>,
}

struct Fighter {
    /// 참여를 시작한 때의 레벨.
    level: u8,
    /// 이번 참여 동안 들고 싸운 무기의 공격력 비율(%) 가운데 가장 큰 것. 큰 은혜를 든 무기를
    /// 나중에 꺼내 몫을 피하지 못하게 하고, 작은 무기로 바꿔도 줄지 않는다.
    power: u32,
    /// 마지막으로 싸운 틱.
    last_at: u32,
    /// 참여 중인지. 빠져도 점수는 남는다.
    active: bool,
    points: u8,
    /// 마지막으로 점수를 얻은 구간.
    window: u32,
    /// 보스의 체력이 절반 넘게 남았을 때 싸우기 시작했으면 그 구간. 빠졌다가 돌아온 것도 시작이다.
    began: Option<u32>,
}

/// 싸워서 달라진 것.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct News {
    /// 새로 참여했거나, 빠졌다가 돌아왔거나, 더 큰 은혜를 든 무기를 꺼내 몫이 달라졌다.
    pub reweighed: bool,
    /// 점수가 올랐으면 새 점수.
    pub points: Option<u8>,
}

impl Fighters {
    /// `window`번째 구간에 싸웠다. 점수는 구간마다 1점이고 `need`까지만 센다.
    /// `power`는 손에 든 무기의 공격력 비율(%).
    pub fn fought(
        &mut self,
        name: String,
        (level, power): (u8, u32),
        now: u32,
        window: u32,
        need: u8,
    ) -> News {
        let mut first = false;
        let fighter = self.by_name.entry(name).or_insert_with(|| {
            first = true;
            Fighter {
                level,
                power,
                last_at: now,
                active: false,
                points: 0,
                window,
                began: None,
            }
        });
        let joined = !fighter.active;
        let reweighed = joined || power > fighter.power;
        if joined {
            fighter.active = true;
            fighter.level = level;
        }
        if reweighed {
            fighter.power = power;
        }
        fighter.last_at = now;
        let scored = (first || fighter.window != window) && fighter.points < need;
        fighter.window = window;
        fighter.points += u8::from(scored);
        News {
            reweighed,
            points: scored.then_some(fighter.points),
        }
    }

    /// `oldest`부터 한 번도 싸우지 않은 사람을 뺀다. 빠진 사람이 있으면 `true`.
    pub fn drop_idle(&mut self, oldest: u32) -> bool {
        let mut dropped = false;
        for fighter in self.by_name.values_mut() {
            if fighter.active && fighter.last_at < oldest {
                fighter.active = false;
                dropped = true;
            }
        }
        dropped
    }

    /// 한 사람을 바로 뺀다. 점수는 남는다. 참여 중이었으면 `true`.
    pub fn drop_out(&mut self, name: &str) -> bool {
        let fighter = self.by_name.get_mut(name);
        fighter.is_some_and(|fighter| std::mem::take(&mut fighter.active))
    }

    pub fn is_active(&self, name: &str) -> bool {
        self.by_name.get(name).is_some_and(|fighter| fighter.active)
    }

    /// 참여 중인 사람의 이름.
    pub fn active(&self) -> impl Iterator<Item = &str> {
        let active = self.by_name.iter().filter(|(_, fighter)| fighter.active);
        active.map(|(name, _)| name.as_str())
    }

    /// 누군가 마지막으로 싸운 틱. 아무도 싸운 적이 없으면 `None`.
    pub fn last_at(&self) -> Option<u32> {
        self.by_name.values().map(|fighter| fighter.last_at).max()
    }

    /// 지금 참여 중인 사람들과 싸울 때 보스의 최대 체력.
    pub fn boss_hp(&self, rules: &Boss) -> u32 {
        let active = self.by_name.values().filter(|fighter| fighter.active);
        let extra = active.map(|fighter| {
            let weight = rules.hp_per_level_sq * u32::from(fighter.level).pow(2);
            u64::from(weight) * u64::from(fighter.power) / 100
        });
        let hp = u64::from(rules.hp_base) + extra.sum::<u64>();
        hp.min(MOST_HP.into()) as u32
    }

    /// 점수만 지운다. 싸운 때와 몫은 남겨야 보스의 체력과 처음으로 되돌릴 때가 달라지지 않는다.
    pub fn forget_points(&mut self, name: &str) {
        if let Some(fighter) = self.by_name.get_mut(name) {
            (fighter.points, fighter.began) = (0, None);
        }
    }

    /// `name`이 보스의 체력이 절반 넘게 남은 `window`번째 구간에 싸우기 시작했다.
    pub fn starts_early(&mut self, name: &str, window: u32) {
        if let Some(fighter) = self.by_name.get_mut(name) {
            fighter.began = Some(window);
        }
    }

    /// 쌓은 점수. 없으면 `None`.
    pub fn points(&self, name: &str) -> Option<u8> {
        let fighter = self.by_name.get(name)?;
        (fighter.points > 0).then_some(fighter.points)
    }

    /// 점수가 있는 사람. 빠진 사람도 들어 있다.
    fn scored(self) -> impl Iterator<Item = (String, Fighter)> {
        self.by_name.into_iter().filter(|(_, f)| f.points > 0)
    }

    pub fn names(self) -> impl Iterator<Item = String> {
        self.scored().map(|(name, _)| name)
    }

    /// `window`번째 구간에 보스가 쓰러졌다. 점수가 있는 사람마다 이름과, 모자란 때에는 필요한 점수.
    pub fn results(self, window: u32, usual: u8) -> impl Iterator<Item = (String, Option<u8>)> {
        self.scored().map(move |(name, fighter)| {
            let need = needed(fighter.began, window, usual);
            (name, (fighter.points < need).then_some(need))
        })
    }
}

/// `ended`번째 구간에 쓰러진 보스의 보상을 받는 데 필요한 점수. 일찍부터 싸운 사람은 그때부터
/// 지나온 구간보다 하나 적게만 있으면 된다. 금방 쓰러뜨리면 여섯 구간이 지나지 않기 때문이고,
/// 하나를 빼는 것은 보스가 새 구간에 들어서자마자 쓰러지면 그 구간에는 때릴 틈이 없기 때문이다.
fn needed(began: Option<u32>, ended: u32, usual: u8) -> u8 {
    let passed = began.map_or(usual.into(), |began| ended - began);
    passed.clamp(1, usual.into()) as u8
}

#[cfg(test)]
mod tests {
    use super::needed;

    #[test]
    fn quick_fights_need_fewer_points() {
        // 모두 여섯째 구간에 때리기 시작했다. 쓰러진 구간마다 필요한 점수.
        let need = |ended| needed(Some(5), ended, 6);
        assert_eq!(
            [5, 6, 7, 9, 10, 11, 12, 34].map(need),
            [1, 1, 2, 4, 5, 6, 6, 6]
        );
        // 막판에 온 사람은 언제나 여섯이다.
        assert_eq!(needed(None, 5, 6), 6);
    }
}
