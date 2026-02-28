use std::collections::BTreeMap;

use crate::data::monster::Boss;

/// 보스와 싸운 사람들. 이름([`crate::entry::name_key`])으로 기억해서 죽거나 다시 접속해도 이어진다.
/// 보상을 줄 때 난수를 쓰므로 언제나 같은 순서로 꺼내야 한다.
#[derive(Default)]
pub(super) struct Fighters {
    by_name: BTreeMap<String, Fighter>,
}

struct Fighter {
    /// 참여를 시작한 때의 레벨.
    level: u8,
    /// 마지막으로 싸운 틱.
    last_at: u32,
    /// 참여 중인지. 빠져도 점수는 남는다.
    active: bool,
    points: u8,
    /// 마지막으로 점수를 얻은 구간.
    window: u32,
}

/// 싸워서 달라진 것.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct News {
    /// 새로 참여했거나 빠졌다가 돌아왔다.
    pub joined: bool,
    /// 점수가 올랐으면 새 점수.
    pub points: Option<u8>,
}

impl Fighters {
    /// `window`번째 구간에 싸웠다. 점수는 구간마다 1점이고 `need`까지만 센다.
    pub fn fought(&mut self, name: String, level: u8, now: u32, window: u32, need: u8) -> News {
        let mut first = false;
        let fighter = self.by_name.entry(name).or_insert_with(|| {
            first = true;
            Fighter {
                level,
                last_at: now,
                active: false,
                points: 0,
                window,
            }
        });
        let joined = !fighter.active;
        if joined {
            fighter.active = true;
            fighter.level = level;
        }
        fighter.last_at = now;
        let scored = (first || fighter.window != window) && fighter.points < need;
        fighter.window = window;
        fighter.points += u8::from(scored);
        News {
            joined,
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
        let extra = active.map(|f| rules.hp_per_level_sq * u32::from(f.level).pow(2));
        rules.hp_base + extra.sum::<u32>()
    }

    /// 점수만 지운다. 싸운 때와 몫은 남겨야 보스의 체력과 처음으로 되돌릴 때가 달라지지 않는다.
    pub fn forget_points(&mut self, name: &str) {
        if let Some(fighter) = self.by_name.get_mut(name) {
            fighter.points = 0;
        }
    }

    /// 쌓은 점수. 없으면 `None`.
    pub fn points(&self, name: &str) -> Option<u8> {
        let fighter = self.by_name.get(name)?;
        (fighter.points > 0).then_some(fighter.points)
    }

    /// 점수가 있는 사람마다 이름과 점수. 빠진 사람도 들어 있다.
    pub fn scores(self) -> impl Iterator<Item = (String, u8)> {
        let scored = self.by_name.into_iter().filter(|(_, f)| f.points > 0);
        scored.map(|(name, fighter)| (name, fighter.points))
    }
}
