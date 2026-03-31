//! 앞의 상태와 이 프레임에 일어난 일로 지금의 상태를 다시 계산해 본다.

use std::ops::RangeInclusive;

use protocol::{ServerMsg, reject, slot, status};

use super::{Notes, Own};
use crate::check::focus::Practice;
use crate::check::vitals::OwnStats;
use crate::check::{Findings, Violation};
use crate::rules::{Grown, MAX_LEVEL, MonsterKind, Prize, in_town};

/// 이 프레임에 받은 보상을 까닭으로 나눈 것.
#[derive(Default)]
struct Paid {
    boss: bool,
    help: bool,
    /// 때린 몫마다 경험치와 골드.
    blows: Vec<(u32, u32)>,
}

impl Own<'_> {
    /// 앞의 상태에서 이 프레임의 일들로 지금의 상태가 되는지 본다.
    pub(super) fn explain(
        &mut self,
        tick: u32,
        before: OwnStats,
        was_dead: bool,
        mut notes: Notes,
        out: &mut Findings,
    ) {
        let rules = self.rules;
        let now = notes.now.unwrap_or(before);
        let changed = self
            .gear
            .settle(tick, &before, &now, &notes.trade, rules, out);
        out.check(
            self.gear.in_slot(slot::MAIN).map(|stack| stack.item) == Some(self.hand),
            Violation::WrongGear,
            || format!("tick {tick}, 손에 {}, {:?}", self.hand, self.gear.items()),
        );
        self.judge_rejects(tick, was_dead, &notes.rejects, out);

        let ability = |level| rules.ability(level, self.gear.items(), self.gear.boons());
        let causes = &mut notes.causes;
        causes.geared = ability(before.level)
            .filter(|_| changed)
            .map(|ability| (ability.max_hp, ability.max_mp));
        // 끝나는 틱에도 마지막으로 한 번 회복한다.
        causes.regen = self.effects.value(status::REGEN, tick.saturating_sub(1));

        // 값이 바뀌었는데 `Stats`가 오지 않은 것은 옛 값으로 설명되지 않는다.
        let told = notes.now.is_some();
        let kind = |kind| if told { kind } else { Violation::MissingStats };
        let detail = || format!("tick {tick}, {before:?} → {now:?}, {causes:?}");
        out.check(
            causes.explain_hp(&before, &now, was_dead, rules)
                && causes.explain_mp(&before, &now, was_dead, rules),
            kind(Violation::UnexplainedVitals),
            detail,
        );
        out.check(
            causes.explain_progress(&before, &now),
            kind(Violation::LostProgress),
            detail,
        );
        let fits = ability(now.level).is_some_and(|ability| {
            let atks = self
                .effects
                .scaled(ability.atk, status::ATK_UP, status::ATK_DOWN, tick);
            let defs = self
                .effects
                .scaled(ability.def, status::DEF_UP, status::DEF_DOWN, tick);
            (now.max_hp, now.max_mp) == (ability.max_hp, ability.max_mp)
                && atks.contains(&now.atk)
                && defs.contains(&now.def)
        });
        out.check(fits, kind(Violation::BadStats), || {
            format!(
                "tick {tick}, {now:?}, 장비 {:?}, 효과 {:?}",
                self.gear.items(),
                self.effects
            )
        });

        self.check_rewards(tick, &notes, before.level..=now.level, out);
        let fought = notes.struck || !notes.accepted.is_empty();
        let practice = Practice {
            fought: self.weapon().filter(|_| fought).map(|weapon| weapon.id),
            levels: (before.level, now.level),
            most: self.gear.boons().kinds_at_once(),
            told: notes.focus,
        };
        self.focus.follow(tick, practice, rules, out);
        self.stats = Some(now);
    }

    fn check_rewards(
        &self,
        tick: u32,
        notes: &Notes,
        levels: RangeInclusive<u8>,
        out: &mut Findings,
    ) {
        let (rules, rebirths) = (self.rules, self.boons().total());
        let me = |level| Grown { level, rebirths };
        let mut paid = Paid::default();
        for &(exp, gold, help) in &notes.rewards {
            let prize = levels
                .clone()
                .find_map(|level| rules.prize(me(level), exp, gold, help));
            match prize {
                Some(Prize::Boss) => paid.boss = true,
                Some(Prize::Monster) if help => paid.help = true,
                Some(Prize::Monster) => paid.blows.push((exp, gold)),
                None => {}
            }
            let detail = || {
                format!(
                    "tick {tick}, 레벨 {levels:?}, 환생 {rebirths}번, 경험치 {exp}, 골드 {gold}, 도움 {help}"
                )
            };
            out.check(prize.is_some(), Violation::BadReward, detail);
        }
        self.check_boss_reward(tick, notes, paid.boss, out);

        // 내가 때린 것이 쓰러지는 것을 빠짐없이 보았을 때만 그것과 견준다. 화면 밖에서 함께
        // 쓰러진 것이나 남을 도와서 받은 것은 무엇의 몫인지 모른다.
        let slain = notes.slain.iter().filter_map(|&kind| rules.monster(kind));
        let slain: Vec<_> = slain.collect();
        if !slain.is_empty() && paid.blows.len() <= slain.len() {
            let fits = |fit: &dyn Fn(&MonsterKind, Grown) -> bool| {
                let mut levels = levels.clone();
                levels.any(|level| slain.iter().any(|kind| fit(kind, me(level))))
            };
            let from = || {
                let slain = &notes.slain;
                format!("tick {tick}, 레벨 {levels:?}, 환생 {rebirths}번, {slain:?}번에게서")
            };
            for &(exp, gold) in &paid.blows {
                out.check(
                    fits(&|kind, me| rules.pays(kind, me, exp, gold)),
                    Violation::BadReward,
                    || format!("{} 경험치 {exp}, 골드 {gold}", from()),
                );
            }
            let finds = match paid.help || paid.boss {
                true => &[],
                false => &notes.trade.finds[..],
            };
            for find in finds {
                let tier = match *find {
                    ServerMsg::Loot { item, .. } => rules.item(item).map(|gear| gear.tier),
                    _ => continue,
                };
                out.check(
                    fits(&|kind, me| tier == Some(rules.tier_from(kind, me))),
                    Violation::BadReward,
                    || format!("{} {tier:?}단계 장비", from()),
                );
            }
        }
        // 보상 없이 장비가 생기지 않는다. 30레벨은 경험치를 받지 않아, 몫이 작아 골드도 0이면
        // `Reward` 없이 장비만 올 수 있다.
        let silent = *levels.start() == MAX_LEVEL;
        out.check(
            notes.trade.finds.is_empty() || !notes.rewards.is_empty() || silent,
            Violation::BadReward,
            || format!("tick {tick}, 보상 없이 {:?}", notes.trade.finds),
        );
    }

    /// 보스는 충분히 함께 싸운 사람에게만, 그리고 그런 사람 모두에게 장비 하나를 꼭 준다.
    fn check_boss_reward(&self, tick: u32, notes: &Notes, paid: bool, out: &mut Findings) {
        let (rules, points, finds) = (&self.rules.boss, notes.points, &notes.trade.finds);
        // 점수가 있는 채 접속했으면 언제부터 싸웠는지 모른다.
        let fought = notes.began.map_or(0, |began| tick - began.tick);
        let began_at = notes.began.and_then(|began| began.hp_pct);
        // 체력이 절반도 남지 않았을 때 온 사람은 언제나 다 채워야 한다. 보이는 것은 1% 단위다.
        let least = match began_at {
            Some(..49) => rules.points_needed,
            _ => rules.least_points(fought),
        };
        out.check(
            !paid || points >= least && !finds.is_empty(),
            Violation::BadBoss,
            || format!("tick {tick}, {points}점에 보스 보상, 장비 {finds:?}"),
        );
        // 공격력 은혜를 지닌 사람이 하나도 없으면 줄지 않는다. 남의 은혜는 모르므로 내 것만 본다.
        let mut worn = self.gear.items().iter().filter(|it| it.slot != slot::BAG);
        let blessed = worn.all(|it| {
            let weapon = self.rules.weapon_of(it.item);
            weapon.is_none_or(|weapon| self.boons().power(weapon.id) > 0)
        });
        let early = blessed && notes.began.is_some_and(|began| !began.again) && began_at > Some(55);
        let enough = match early {
            true => rules.most_points(fought),
            false => rules.points_needed,
        };
        out.check(
            !notes.felled || paid || points < enough,
            Violation::BadBoss,
            || format!("tick {tick}, {points}점인데 보스 보상이 없음"),
        );
    }

    /// `was_dead`는 이 프레임 앞에 이미 죽어 있었는지. 죽은 사람의 요청에는 채팅 말고는 답하지 않는다.
    fn judge_rejects(&mut self, tick: u32, was_dead: bool, rejects: &[u8], out: &mut Findings) {
        for &code in rejects {
            let (fighting, in_town) = (self.is_fighting(tick), in_town(self.at));
            let answer = self.gear.refused(code, fighting, in_town, self.rules);
            // 화면이 조금 늦어 이미 달라진 것을 모르고 보낸 요청은 거절될 수 있다.
            let may_happen = match code {
                reject::CHAT_LIMIT => true,
                reject::OUT_OF_RANGE
                | reject::NOT_ENOUGH_MP
                | reject::COOLDOWN
                | reject::NOT_IN_TOWN
                | reject::NOT_FOUND
                | reject::ALREADY_FULL => !was_dead,
                _ => false,
            };
            out.check(
                answer.unwrap_or(may_happen),
                Violation::UnexpectedReject,
                || format!("tick {tick}, 코드 {code}, 죽어 있었는지 {was_dead}"),
            );
        }
    }

    /// 앞뒤와 상관없이 언제나 맞아야 하는 값.
    pub(super) fn check_limits(&self, msg: &ServerMsg, out: &mut Findings) {
        let &ServerMsg::Stats { exp_need: need, .. } = msg else {
            return;
        };
        let Some(stats) = OwnStats::heard(msg) else {
            return;
        };
        let gear = &self.gear;
        let ability = self.rules.ability(stats.level, gear.items(), gear.boons());
        let ok = ability.is_some_and(|a| (a.max_hp, a.max_mp) == (stats.max_hp, stats.max_mp))
            && stats.progress_fits(need)
            && stats.hp <= stats.max_hp
            && stats.mp <= stats.max_mp
            && stats.hp_potion.max(stats.mp_potion) <= self.rules.shop.potion.max;
        out.check(ok, Violation::BadStats, || {
            format!("{msg:?}, 장비 {:?}", self.gear.items())
        });
    }
}
