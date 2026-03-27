//! 앞의 상태와 이 프레임에 일어난 일로 지금의 상태를 다시 계산해 본다.

use std::ops::RangeInclusive;

use protocol::{ServerMsg, reject, slot, status};

use super::{Notes, Own};
use crate::check::focus::Practice;
use crate::check::vitals::OwnStats;
use crate::check::{Findings, Violation};
use crate::rules::{Grown, MAX_LEVEL, Prize, in_town};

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
        for &(exp, gold, help) in &notes.rewards {
            let rebirths = self.boons().total();
            let prize = levels.clone().find_map(|level| {
                let me = Grown { level, rebirths };
                self.rules.prize(me, exp, gold, help)
            });
            let detail = || {
                format!(
                    "tick {tick}, 레벨 {levels:?}, 환생 {rebirths}번, 경험치 {exp}, 골드 {gold}, 도움 {help}"
                )
            };
            out.check(prize.is_some(), Violation::BadReward, detail);
            // 보스는 충분히 함께 싸운 사람에게만, 장비 하나를 꼭 준다. 점수가 있는 채 접속했으면
            // 언제부터 싸웠는지 모른다.
            let fought = notes.began.map_or(0, |began| tick - began);
            let least = self.rules.boss.least_points(fought);
            let earned = notes.points >= least && !notes.trade.finds.is_empty();
            out.check(
                prize != Some(Prize::Boss) || earned,
                Violation::BadBoss,
                || {
                    let finds = &notes.trade.finds;
                    format!(
                        "tick {tick}, {}점에 보스 보상, 장비 {finds:?}",
                        notes.points
                    )
                },
            );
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
