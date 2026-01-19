//! 나에게만 오는 숫자(`Stats`, `Reward`)가 받은 피해와 규칙으로 설명되는지 검사한다.

use protocol::{ServerMsg, hit_kind};

use super::{Finding, Violation};
use crate::map::Pos;
use crate::rules::{Job, MAX_LEVEL, Rules, exp_need, in_town, total_exp};

/// 맞은 뒤 이만큼은 저절로 회복되지 않는다.
const NO_REGEN_TICKS: u32 = 50;
/// 저절로 한 번에 회복하는 최대 비율. 마을에서 1초에 한 번일 때다.
const MAX_REGEN: f64 = 0.10;
/// 죽을 때 잃는 경험치 비율.
const DEATH_LOSS: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnStats {
    pub level: u8,
    exp: u32,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    max_mp: u16,
}

impl OwnStats {
    /// 남들에게 보여야 하는 체력(%). 살아 있으면 1 이상이다.
    pub fn hp_pct(&self) -> u8 {
        let pct = u32::from(self.hp) * 100 / u32::from(self.max_hp.max(1));
        pct.clamp(u32::from(self.hp > 0), 100) as u8
    }
}

/// 프레임 하나에서 내 값이 바뀐 이유들.
#[derive(Default)]
struct Causes {
    /// 온 순서대로 (양, 회복인지).
    hits: Vec<(u16, bool)>,
    reward: u32,
    level_up: Option<u8>,
    died: bool,
    revived: bool,
    /// 스킬에 쓴 마력.
    spent: u16,
}

pub struct Vitals<'a> {
    rules: &'a Rules,
    self_id: u16,
    job_id: u8,
    job: Option<&'a Job>,
    at: Pos,
    stats: Option<OwnStats>,
    dead: bool,
    /// 마지막으로 맞은 tick.
    hurt: Option<u32>,
}

impl<'a> Vitals<'a> {
    pub fn new(rules: &'a Rules) -> Self {
        Self {
            rules,
            self_id: 0,
            job_id: 0,
            job: None,
            at: (0, 0),
            stats: None,
            dead: false,
            hurt: None,
        }
    }

    pub fn job_id(&self) -> u8 {
        self.job_id
    }

    /// `Stats`를 받기 전에는 `None`.
    pub fn stats(&self) -> Option<&OwnStats> {
        self.stats.as_ref()
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    /// 스트림으로 온 프레임 하나.
    pub fn frame(&mut self, tick: u32, msgs: &[ServerMsg], out: &mut Vec<Finding>) {
        let mut causes = Causes::default();
        let mut latest = None;
        let was_dead = self.dead;
        let was_in_town = in_town(self.at);
        for msg in msgs {
            match *msg {
                ServerMsg::Welcome {
                    self_id, job, x, y, ..
                } => {
                    (self.self_id, self.job_id) = (self_id, job);
                    self.job = self.rules.job(job);
                    self.at = (x, y);
                }
                ServerMsg::StepAck { x, y, ok, .. } => {
                    if ok && self.dead {
                        out.push(Finding::new(
                            Violation::HeldMove,
                            format!("tick {tick}, 죽은 내가 걸음"),
                        ));
                    }
                    self.at = (x, y);
                }
                ServerMsg::Hit {
                    dst, amount, kind, ..
                } if dst == self.self_id => {
                    let heal = kind == hit_kind::HEAL;
                    if self.dead || (!heal && was_in_town && in_town(self.at)) {
                        out.push(Finding::new(
                            Violation::BadHit,
                            format!("tick {tick}, 죽었거나 마을에 있는 나, {msg:?}"),
                        ));
                    }
                    causes.hits.push((amount, heal));
                }
                ServerMsg::Death { id } if id == self.self_id => {
                    if std::mem::replace(&mut self.dead, true) {
                        out.push(Finding::new(
                            Violation::UnknownDeath,
                            format!("tick {tick}, 이미 죽은 나"),
                        ));
                    }
                    causes.died = true;
                }
                ServerMsg::Teleport { id, x, y } if id == self.self_id => {
                    self.at = (x, y);
                    causes.revived = std::mem::take(&mut self.dead);
                }
                ServerMsg::Reward { exp, gold } => {
                    causes.reward += exp;
                    if gold != 0 {
                        out.push(Finding::new(Violation::NotYet, format!("{msg:?}")));
                    }
                }
                ServerMsg::LevelUp { id, level } if id == self.self_id => {
                    causes.level_up = Some(level);
                }
                ServerMsg::Cooldown { slot, .. } => {
                    let skill = self.rules.skills(self.job_id).find(|s| s.slot == slot);
                    causes.spent += skill.map_or(0, |s| s.mp);
                }
                ServerMsg::Stats {
                    level,
                    exp,
                    hp,
                    max_hp,
                    mp,
                    max_mp,
                    ..
                } => {
                    self.check_rules(msg, out);
                    latest = Some(OwnStats {
                        level,
                        exp,
                        hp,
                        max_hp,
                        mp,
                        max_mp,
                    });
                }
                _ => {}
            }
        }

        if let Some(before) = self.stats {
            match latest {
                Some(now) => {
                    let regen = was_in_town
                        || in_town(self.at)
                        || self
                            .hurt
                            .is_none_or(|hurt| tick.saturating_sub(hurt) >= NO_REGEN_TICKS);
                    let mut explain = |kind, ok: bool| {
                        if !ok {
                            out.push(Finding::new(
                                kind,
                                format!("tick {tick}, {before:?} → {now:?}, {causes}"),
                            ));
                        }
                    };
                    let alive = !was_dead || causes.revived;
                    explain(
                        Violation::UnexplainedVitals,
                        causes.explain_hp(&before, &now, alive, regen)
                            && causes.explain_mp(&before, &now),
                    );
                    explain(
                        Violation::LostProgress,
                        causes.explain_progress(&before, &now),
                    );
                }
                None if causes.must_change(&before) => out.push(Finding::new(
                    Violation::MissingStats,
                    format!("tick {tick}, {causes}"),
                )),
                None => {}
            }
        }
        if causes.hits.iter().any(|&(_, heal)| !heal) {
            self.hurt = Some(tick);
        }
        self.stats = latest.or(self.stats);
    }

    /// 앞뒤와 상관없이 언제나 맞아야 하는 값.
    fn check_rules(&self, msg: &ServerMsg, out: &mut Vec<Finding>) {
        let &ServerMsg::Stats {
            level,
            exp,
            exp_need: need,
            hp,
            max_hp,
            mp,
            max_mp,
            atk,
            def,
            gold,
            hp_potion,
            mp_potion,
        } = msg
        else {
            return;
        };
        if gold != 0 || hp_potion != 0 || mp_potion != 0 {
            out.push(Finding::new(Violation::NotYet, format!("{msg:?}")));
        }
        let Some(job) = self.job else {
            return;
        };
        let expected = job.ability(level);
        // 철벽을 쓰는 동안에는 방어력이 절반까지 더 높을 수 있다.
        let def_fits = (expected.def..=expected.def + expected.def.div_ceil(2)).contains(&def);
        let exp_fits = level >= MAX_LEVEL || (need == exp_need(level) && exp < need);
        let ok = (1..=MAX_LEVEL).contains(&level)
            && (max_hp, max_mp, atk) == (expected.max_hp, expected.max_mp, expected.atk)
            && def_fits
            && exp_fits
            && hp <= max_hp
            && mp <= max_mp;
        if !ok {
            out.push(Finding::new(Violation::BadStats, format!("{msg:?}")));
        }
    }
}

impl Causes {
    /// 맞은 만큼 줄고, 저절로 회복한 만큼만 더 남을 수 있다.
    fn explain_hp(&self, before: &OwnStats, now: &OwnStats, alive: bool, regen: bool) -> bool {
        let max = now.max_hp;
        let regen = if regen { regen_cap(max) } else { 0 };
        let after = |hp: u16| {
            self.hits.iter().fold(hp, |hp, &(amount, heal)| {
                if heal {
                    hp.saturating_add(amount).min(max)
                } else {
                    hp.saturating_sub(amount)
                }
            })
        };
        if self.died {
            return now.hp == 0 && after(before.hp) == 0;
        }
        if !alive {
            return now.hp == 0;
        }
        let (low, high) = if self.revived {
            (max, max)
        } else if self.level_up.is_some() {
            // 체력을 채운 것과 맞은 것 중 무엇이 먼저인지는 정해져 있지 않다.
            (after(max), max)
        } else {
            let low = after(before.hp);
            (low, low.saturating_add(regen).min(max))
        };
        now.hp > 0 && (low..=high).contains(&now.hp)
    }

    fn explain_mp(&self, before: &OwnStats, now: &OwnStats) -> bool {
        let max = now.max_mp;
        let Some(low) = before.mp.checked_sub(self.spent) else {
            return false;
        };
        let high = if self.level_up.is_some() || self.revived {
            max
        } else {
            low.saturating_add(regen_cap(max)).min(max)
        };
        (low..=high).contains(&now.mp)
    }

    fn explain_progress(&self, before: &OwnStats, now: &OwnStats) -> bool {
        let level_told = match self.level_up {
            Some(level) => level == now.level && now.level > before.level,
            None => now.level == before.level,
        };
        // 최고 레벨에서는 경험치가 더 쌓이지 않는다.
        if !level_told || now.level >= MAX_LEVEL {
            return level_told;
        }
        let earned = total_exp(before.level, before.exp) + self.reward;
        let now_total = total_exp(now.level, now.exp);
        if !self.died {
            return now_total == earned;
        }
        // 같은 틱에 받은 보상까지 깎였는지와 소수점을 어떻게 버렸는지는 정해져 있지 않다.
        let most = (f64::from(before.exp + self.reward) * DEATH_LOSS).ceil() as u32;
        let least = match self.level_up {
            Some(_) => 0,
            None => (f64::from(before.exp) * DEATH_LOSS).floor() as u32,
        };
        (earned.saturating_sub(most)..=earned - least).contains(&now_total)
    }

    /// 이 일들이 있었다면 반드시 `Stats`가 와야 한다.
    fn must_change(&self, before: &OwnStats) -> bool {
        self.hits.iter().any(|&(amount, heal)| !heal && amount > 0)
            || (self.reward > 0 && before.level < MAX_LEVEL)
            || self.level_up.is_some()
            || self.died
            || self.revived
            || self.spent > 0
    }
}

impl std::fmt::Display for Causes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "(양, 회복) {:?}, 경험치 {}, 레벨업 {:?}, 죽음 {}, 부활 {}, 쓴 마력 {}",
            self.hits, self.reward, self.level_up, self.died, self.revived, self.spent
        )
    }
}

fn regen_cap(max: u16) -> u16 {
    (f64::from(max) * MAX_REGEN).ceil() as u16
}

#[cfg(test)]
mod tests {
    use protocol::hit_kind::{HEAL, NORMAL};

    use super::*;
    use crate::rules::tests::RULES;

    const ME: u16 = 1;
    const FIELD: Pos = (90, 128);
    const TOWN: Pos = (128, 128);

    /// 검사. 체력 72, 마력 22, 방어력 3에서 시작한다.
    fn stats(level: u8, exp: u32, hp: u16, mp: u16) -> ServerMsg {
        let ability = RULES.job(0).unwrap().ability(level);
        ServerMsg::Stats {
            level,
            exp,
            exp_need: exp_need(level),
            hp,
            max_hp: ability.max_hp,
            mp,
            max_mp: ability.max_mp,
            atk: ability.atk,
            def: ability.def,
            gold: 0,
            hp_potion: 0,
            mp_potion: 0,
        }
    }

    fn hit(amount: u16, kind: u8) -> ServerMsg {
        ServerMsg::Hit {
            src: 9,
            dst: ME,
            amount,
            kind,
            hp_pct: 50,
        }
    }

    fn reward(exp: u32) -> ServerMsg {
        ServerMsg::Reward { exp, gold: 0 }
    }

    const DEATH: ServerMsg = ServerMsg::Death { id: ME };
    const REVIVAL: ServerMsg = ServerMsg::Teleport {
        id: ME,
        x: TOWN.0,
        y: TOWN.1,
    };

    struct Me {
        vitals: Vitals<'static>,
        found: Vec<Finding>,
        tick: u32,
    }

    impl Me {
        fn at((x, y): Pos, first: ServerMsg) -> Self {
            let mut me = Self {
                vitals: Vitals::new(&RULES),
                found: Vec::new(),
                tick: 0,
            };
            let welcome = ServerMsg::Welcome {
                version: 1,
                self_id: ME,
                map_hash: 0,
                x,
                y,
                dir: 0,
                job: 0,
                guest: true,
                admin: false,
                name: "나".into(),
            };
            me.next(1, &[welcome, first]);
            me
        }

        /// 맞은 지 얼마 되지 않아 저절로 회복하지 않는, 체력 62인 상태.
        fn fighting() -> Self {
            let mut me = Self::at(FIELD, stats(1, 10, 72, 22));
            me.next(1, &[hit(10, NORMAL), stats(1, 10, 62, 22)]);
            assert_eq!(me.kinds(), []);
            me
        }

        fn next(&mut self, ticks: u32, msgs: &[ServerMsg]) {
            self.tick += ticks;
            self.vitals.frame(self.tick, msgs, &mut self.found);
        }

        fn kinds(&self) -> Vec<Violation> {
            self.found.iter().map(|f| f.kind).collect()
        }
    }

    /// 싸우는 중에 이런 프레임 하나를 받으면 무엇이 잘못됐다고 하는지.
    fn judge(msgs: &[ServerMsg]) -> Vec<Violation> {
        let mut me = Me::fighting();
        me.next(1, msgs);
        me.kinds()
    }

    #[test]
    fn health_falls_by_exactly_the_damage_shown() {
        assert_eq!(judge(&[hit(10, NORMAL), stats(1, 10, 52, 22)]), []);
        let wrong = [Violation::UnexplainedVitals];
        assert_eq!(judge(&[hit(10, NORMAL), stats(1, 10, 51, 22)]), wrong);
        assert_eq!(judge(&[hit(10, NORMAL), stats(1, 10, 53, 22)]), wrong);
        assert_eq!(judge(&[stats(1, 10, 63, 22)]), wrong, "맞자마자 회복");
        assert_eq!(judge(&[hit(10, NORMAL)]), [Violation::MissingStats]);
    }

    #[test]
    fn health_comes_back_only_after_a_calm_moment_or_in_town() {
        let mut me = Me::fighting();
        me.next(50, &[stats(1, 10, 63, 22)]);
        me.next(10, &[hit(1, HEAL), stats(1, 10, 64, 22)]);
        assert_eq!(me.kinds(), []);
        me.next(10, &[stats(1, 10, 72, 22)]);
        assert_eq!(me.kinds(), [], "한 번에 10%까지");
        me.next(1, &[hit(20, NORMAL), stats(1, 10, 52, 22)]);
        me.next(60, &[stats(1, 10, 62, 22)]);
        assert_eq!(me.kinds(), [Violation::UnexplainedVitals]);

        let mut me = Me::at(TOWN, stats(1, 0, 30, 22));
        me.next(1, &[stats(1, 0, 37, 22)]);
        assert_eq!(me.kinds(), []);
    }

    #[test]
    fn a_skill_costs_its_mana() {
        let strike = ServerMsg::Cooldown { slot: 0, ms: 4000 };
        assert_eq!(judge(&[strike.clone(), stats(1, 10, 62, 18)]), []);
        assert_eq!(judge(&[strike.clone(), stats(1, 10, 62, 20)]), []);
        let wrong = [Violation::UnexplainedVitals];
        assert_eq!(judge(&[strike.clone(), stats(1, 10, 62, 17)]), wrong);
        assert_eq!(judge(&[strike.clone(), stats(1, 10, 62, 22)]), wrong);
        assert_eq!(judge(&[stats(1, 10, 62, 18)]), wrong);
        assert_eq!(judge(&[strike]), [Violation::MissingStats]);
    }

    #[test]
    fn progress_follows_rewards() {
        let up = |level| ServerMsg::LevelUp { id: ME, level };
        assert_eq!(judge(&[reward(5), stats(1, 15, 62, 22)]), []);
        assert_eq!(judge(&[reward(11), up(2), stats(2, 1, 84, 24)]), []);
        // 레벨이 오르고 나서 맞을 수도 있다.
        let hurt = [hit(9, NORMAL), reward(11), up(2), stats(2, 1, 75, 24)];
        assert_eq!(judge(&hurt), []);

        let wrong = [Violation::LostProgress];
        assert_eq!(judge(&[reward(5), stats(1, 14, 62, 22)]), wrong);
        assert_eq!(judge(&[stats(1, 9, 62, 22)]), wrong);
        assert_eq!(
            judge(&[reward(11), stats(2, 1, 84, 24)]).last(),
            wrong.last()
        );
        assert_eq!(judge(&[reward(5)]), [Violation::MissingStats]);

        let mut me = Me::at(FIELD, stats(2, 0, 84, 24));
        me.next(1, &[stats(1, 0, 72, 22)]);
        assert_eq!(me.kinds().last(), wrong.last());
    }

    #[test]
    fn dying_costs_a_twentieth_of_the_level_and_revival_fills_everything() {
        let last_blow = [hit(99, NORMAL), DEATH];
        let die = |exp| [&last_blow[..], &[stats(3, exp, 0, 26)]].concat();
        let me = || Me::at(FIELD, stats(3, 100, 96, 26));

        let mut fine = me();
        fine.next(1, &die(95));
        assert!(fine.vitals.is_dead());
        fine.next(30, &[REVIVAL, stats(3, 95, 96, 26)]);
        assert!(!fine.vitals.is_dead());
        assert_eq!(fine.kinds(), []);

        for exp in [100, 90] {
            let mut unfair = me();
            unfair.next(1, &die(exp));
            assert_eq!(unfair.kinds(), [Violation::LostProgress], "{exp}");
        }

        let mut weak = me();
        weak.next(1, &die(95));
        weak.next(30, &[REVIVAL, stats(3, 95, 50, 26)]);
        assert_eq!(weak.kinds(), [Violation::UnexplainedVitals]);

        let mut early = me();
        early.next(1, &[hit(9, NORMAL), DEATH, stats(3, 95, 0, 26)]);
        assert_eq!(early.kinds(), [Violation::UnexplainedVitals]);
    }

    #[test]
    fn the_dead_neither_walk_nor_get_hurt() {
        let mut me = Me::fighting();
        me.next(1, &[hit(99, NORMAL), DEATH, stats(1, 10, 0, 22)]);
        let step = |ok| ServerMsg::StepAck {
            seq: 1,
            x: 91,
            y: 128,
            ok,
        };
        me.next(1, &[step(false)]);
        assert_eq!(me.kinds(), []);
        me.next(1, &[step(true)]);
        me.next(1, &[hit(5, NORMAL), stats(1, 10, 0, 22)]);
        me.next(1, &[DEATH, stats(1, 10, 0, 22)]);
        assert_eq!(
            me.kinds(),
            [
                Violation::HeldMove,
                Violation::BadHit,
                Violation::UnknownDeath
            ]
        );
    }

    #[test]
    fn nobody_is_hurt_in_town() {
        let mut me = Me::at(TOWN, stats(1, 0, 72, 22));
        me.next(1, &[hit(5, NORMAL), stats(1, 0, 67, 22)]);
        assert_eq!(me.kinds(), [Violation::BadHit]);
    }

    #[test]
    fn numbers_follow_the_job_table() {
        let changed = |change: fn(&mut ServerMsg)| {
            let mut msg = stats(5, 100, 100, 20);
            change(&mut msg);
            Me::at(FIELD, msg).kinds()
        };
        assert_eq!(changed(|_| {}), []);
        assert_eq!(changed(|m| set_def(m, 10)), [], "철벽을 쓰는 중");
        let wrong = [Violation::BadStats];
        assert_eq!(changed(|m| set_def(m, 12)), wrong);
        assert_eq!(changed(|m| *m = stats(5, 500, 100, 20)), wrong);
        assert_eq!(changed(|m| *m = stats(5, 100, 121, 20)), wrong);
        assert_eq!(changed(|m| *m = stats(5, 100, 100, 31)), wrong);
        assert_eq!(changed(|m| *m = stats(31, 0, 100, 20)), wrong);
        assert_eq!(Me::at(FIELD, stats(30, 0, 100, 20)).kinds(), []);
    }

    fn set_def(msg: &mut ServerMsg, value: u16) {
        if let ServerMsg::Stats { def, .. } = msg {
            *def = value;
        }
    }

    #[test]
    fn gold_and_potions_have_not_come_yet() {
        let mut msg = stats(1, 0, 72, 22);
        if let ServerMsg::Stats { gold, .. } = &mut msg {
            *gold = 1;
        }
        assert_eq!(Me::at(FIELD, msg).kinds(), [Violation::NotYet]);
        let gold = ServerMsg::Reward { exp: 1, gold: 3 };
        assert_eq!(judge(&[gold, stats(1, 11, 62, 22)]), [Violation::NotYet]);
    }
}
