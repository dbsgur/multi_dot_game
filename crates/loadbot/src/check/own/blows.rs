//! 내가 때리고, 맞고, 스킬을 쓴 것.

use std::ops::RangeInclusive;

use protocol::{ServerMsg, hit_kind, slot, status};

use super::{Notes, Own};
use crate::check::effects::{Heard, Reasons};
use crate::check::strike::Striker;
use crate::check::vitals::{Blow, left_over, percent};
use crate::check::{Findings, View, Violation};
use crate::rules::{
    HP_POTION, MAX_PERCENT, MP_POTION, SWAP, Skill, damage, floor, in_town, is_on_screen, ticks,
    wounds,
};

impl Own<'_> {
    /// 내가 맞거나 회복했다.
    pub(super) fn take_blow(
        &mut self,
        tick: u32,
        msg: &ServerMsg,
        view: &View<'_>,
        notes: &mut Notes,
        out: &mut Findings,
    ) {
        let &ServerMsg::Hit {
            src,
            amount,
            kind,
            hp_pct,
            ..
        } = msg
        else {
            return;
        };
        let heals = kind == hit_kind::HEAL;
        let own = src == self.self_id;
        notes.healed |= own && heals;
        out.check(
            !self.dead && (heals || !in_town(self.at)),
            Violation::BadHit,
            || format!("tick {tick}, 죽었거나 마을에 있는 나, {msg:?}"),
        );
        if kind == hit_kind::BLOCKED {
            out.check(
                self.is_or_becomes(status::SHIELD, tick, notes),
                Violation::BadStatus,
                || format!("tick {tick}, 보호막이 없는데 {msg:?}"),
            );
        } else {
            notes.causes.blows.push(Blow { amount, heals, own });
        }
        if own && !heals {
            return self.pay_with_hp(tick, msg, hp_pct, notes, out);
        }
        if !heals {
            self.hurt = Some(tick);
        }
        // 보이지 않는 보스에게는 표시해 둔 내려치기만 맞는다.
        out.check(
            !view.is_hidden_boss(src) || view.is_slammed(tick, self.at),
            Violation::BadBoss,
            || format!("tick {tick}, {:?}에서 표시 없이 {msg:?}", self.at),
        );
        if kind == hit_kind::NORMAL {
            let expected = self.expected_wound(tick, src, view, notes);
            out.check(
                expected.is_none_or(|wounds| wounds.contains(&amount)),
                Violation::WrongDamage,
                || {
                    let def = self.stats.map(|stats| stats.def);
                    let slammed = view.is_slammed(tick, self.at);
                    format!("tick {tick}, 내 방어력 {def:?}, 내려칠 자리 {slammed}, {msg:?}")
                },
            );
        }
    }

    /// 내 체력을 떨어뜨리는 스킬의 값으로 내가 나를 깎았다. 깎은 양은 체력을 셈할 때 본다.
    fn pay_with_hp(
        &self,
        tick: u32,
        msg: &ServerMsg,
        hp_pct: u8,
        notes: &Notes,
        out: &mut Findings,
    ) {
        let left = notes.causes.hp_left.zip(self.stats).map(|(ratio, me)| {
            let max_hp = notes.now.map_or(me.max_hp, |now| now.max_hp);
            // 이 틱에 레벨이 올라도 그 전에 깎았을 수 있다.
            [me.max_hp, max_hp].map(|max| percent(left_over(max, ratio), max))
        });
        let over_time = matches!(
            msg,
            ServerMsg::Hit {
                kind: hit_kind::OVER_TIME,
                ..
            }
        );
        out.check(
            over_time && left.is_some_and(|left| left.contains(&hp_pct)),
            Violation::BadHit,
            || format!("tick {tick}, 남아야 할 체력 {left:?}%, {msg:?}"),
        );
    }

    /// 걸려 있거나 이 프레임에 걸리는지. `Status`는 `Hit`보다 뒤에 온다.
    fn is_or_becomes(&self, status: u8, tick: u32, notes: &Notes) -> bool {
        self.effects.has(status, tick) || notes.touched.contains(&(self.self_id, status))
    }

    /// 이 몬스터에게 맞으면 깎일 수 있는 체력. 정확히 셀 수 없으면 `None`.
    fn expected_wound(
        &self,
        tick: u32,
        src: u16,
        view: &View<'_>,
        notes: &Notes,
    ) -> Option<Vec<u32>> {
        let softened = [status::REDUCE, status::SHIELD];
        if softened
            .iter()
            .any(|&status| self.effects.has(status, tick))
            || [src, self.self_id].iter().any(|&id| notes.is_touched(id))
        {
            return None;
        }
        let (before, (kind, effects)) = (self.stats?, view.monster(src)?);
        let now = notes.now.unwrap_or(before);
        let defs = before.def.min(now.def)..=before.def.max(now.def);
        let mut powers = vec![kind.atk];
        if self.rules.is_boss(kind) && view.is_slammed(tick, self.at) {
            powers.push(self.rules.boss.slam_atk);
        }
        let rebirths = self.boons().total();
        let mut wounds = Vec::new();
        for power in powers {
            let atks = effects.atks(power, tick);
            let least = self.rules.wound(kind, *atks.start(), *defs.end(), rebirths);
            let most = self.rules.wound(kind, *atks.end(), *defs.start(), rebirths);
            wounds.extend(least..=most);
        }
        Some(wounds)
    }

    /// 내가 때렸다.
    pub(super) fn land_blow(
        &mut self,
        tick: u32,
        msg: &ServerMsg,
        view: &View<'_>,
        notes: &mut Notes,
        out: &mut Findings,
    ) {
        let &ServerMsg::Hit {
            dst, amount, kind, ..
        } = msg
        else {
            return;
        };
        let detail = || format!("tick {tick}, 내가 때림, {msg:?}");
        if kind == hit_kind::SKILL {
            return self.land_skill(tick, msg, view, notes, out);
        }
        if kind != hit_kind::NORMAL {
            return;
        }
        let (rest, weapon) = (self.rest(), self.weapon());
        let every = weapon.map_or(0, |weapon| {
            self.effects.attack_ticks(weapon.attack_ticks, tick)
        });
        let ok = self.rhythm.strike(tick, every, rest);
        out.check(ok, Violation::TooSoon, detail);
        out.check(!self.dead, Violation::BadHit, detail);
        self.fought = Some(tick);
        notes.struck = true;

        if let Some(atks) = self.atks(tick, notes)
            && let Some((kind, effects)) = view.monster(dst)
            // 끝나자마자 다시 걸린 효과는 그 사이의 세기를 알 수 없다.
            && ![dst, self.self_id].iter().any(|&id| notes.is_touched(id))
        {
            let defs = effects.defs(kind.def, tick);
            let wounds = damage(*atks.start(), *defs.end())..=damage(*atks.end(), *defs.start());
            out.check(wounds.contains(&amount), Violation::WrongDamage, || {
                format!("tick {tick}, 내 공격력 {atks:?}, 방어력 {defs:?}, {msg:?}")
            });
        }
    }

    /// 이 틱에 때리는 동안 있을 수 있는 내 공격력. 이 틱에 바뀌었으면 그 앞뒤 사이다.
    fn atks(&self, tick: u32, notes: &Notes) -> Option<RangeInclusive<u32>> {
        let before = self.stats?;
        let now = notes.now.unwrap_or(before);
        let (mut least, most) = (before.atk.min(now.atk), before.atk.max(now.atk));
        // 버프가 끝났거나 무기를 바꾼 틱에 때려서 레벨이 올랐으면 앞뒤 어느 쪽보다도 약하게 때렸다.
        if before.level != now.level {
            let items = notes.trade.inventory.as_deref();
            let items = items.unwrap_or(self.gear.items());
            let then = self.rules.ability(before.level, items, self.boons())?;
            let then = self.effects.atks(then.atk, tick);
            least = least.min(*then.start());
        }
        Some(least..=most)
    }

    /// 내 스킬이나, 내리고 있는 비나, 되돌려준 피해다.
    fn land_skill(
        &self,
        tick: u32,
        msg: &ServerMsg,
        view: &View<'_>,
        notes: &mut Notes,
        out: &mut Findings,
    ) {
        let &ServerMsg::Hit { dst, amount, .. } = msg else {
            return;
        };
        let me = self.self_id;
        let striker = Striker {
            id: me,
            at: self.at,
            rained_at: notes.leapt.unwrap_or(self.at),
            effects: &self.effects,
            casts: &notes.casts,
            may_reflect: notes.touched.contains(&(me, status::REFLECT)),
            slack: view.slack(dst),
            stepped: 0,
        };
        let at = view.monster_at(dst);
        let sources = notes.strikes.sources(tick, &striker, dst, at, self.rules);
        let nth = notes.strikes.land(me, dst);
        notes.strikes.owe(me, dst, &sources);
        let ok = nth <= sources.most() && !self.dead && !in_town(self.at);
        out.check(ok, Violation::BadHit, || {
            let from = self.at;
            format!("tick {tick}, {from:?}에서 {at:?}에 {nth}번째, {msg:?}")
        });
        // 되돌려준 피해는 맞은 만큼이라 셈하지 않는다.
        if !ok || sources.returned > 0 || notes.is_touched(me) {
            return;
        }
        let Some((kind, effects)) = view.monster(dst) else {
            return;
        };
        let defs = effects.defs(kind.def, tick);
        // 같은 틱에 남이 방어력을 먼저 깎았을 수 있다.
        let defs = match notes.touched.contains(&(dst, status::DEF_DOWN)) {
            true => {
                let least = f64::from(100 - MAX_PERCENT) / 100.0;
                floor(f64::from(kind.def) * least) as u16..=kind.def
            }
            false => defs,
        };
        let powers = sources.skills.iter();
        let mut powers: Vec<_> = powers
            .filter_map(|s| self.power_of(tick, s, notes))
            .collect();
        powers.extend(self.rain.clone().filter(|_| sources.rain));
        let fits = |power| wounds(power, &defs).contains(&amount);
        out.check(
            powers.is_empty() || powers.iter().any(fits),
            Violation::WrongDamage,
            || format!("tick {tick}, 내 스킬의 힘 {powers:?}, 방어력 {defs:?}, {msg:?}"),
        );
    }

    /// 프레임을 읽기 전에, 내 비가 언제 내렸는지 본다.
    pub(super) fn expect_rain(&self, tick: u32, view: &View<'_>, notes: &mut Notes) {
        let [before, now] = self.effects.rained(view.tick(), tick);
        if before {
            let foes = view.sure_foes(|at| is_on_screen(self.at, at, 0));
            notes.strikes.miss(self.self_id, foes);
        }
        // 이 틱에 풀렸으면 때리기 전에 그쳤을 수 있다.
        notes.raining = now && !notes.touched.contains(&(self.self_id, status::RAIN));
    }

    /// 내 스킬과 비가 닿는 몬스터는 모두 맞아야 한다.
    pub(super) fn check_missed(
        &self,
        tick: u32,
        view: &View<'_>,
        notes: &mut Notes,
        out: &mut Findings,
    ) {
        let me = self.self_id;
        for cast in notes.casts.iter().filter(|cast| cast.src == me) {
            let skill = self.rules.skill(cast.skill);
            if let Some(skill) = skill.filter(|skill| skill.strikes_around()) {
                let foes = view.sure_foes(|at| skill.reaches(cast.on, cast.on, at, 0));
                notes.strikes.expect(me, foes);
            } else if skill.is_some_and(Skill::strikes_its_spot) {
                notes.strikes.expect(me, view.sure_foes(|at| at == cast.on));
            }
        }
        if notes.raining {
            let from = notes.leapt.unwrap_or(self.at);
            let foes = view.sure_foes(|at| is_on_screen(from, at, 0));
            notes.strikes.expect(me, foes);
        }
        for (_, dst) in notes.strikes.missed() {
            out.add(Violation::MissedHit, {
                let (from, at) = (self.at, view.monster_at(dst));
                format!("tick {tick}, {from:?}의 나에게 {dst}({at:?})이 맞지 않음")
            });
        }
        for (_, dst, landed, owed) in notes.strikes.short() {
            out.add(
                Violation::MissedHit,
                format!("tick {tick}, 내가 {dst}를 {owed}번 때려야 하는데 {landed}번"),
            );
        }
    }

    /// 방어력을 빼기 전, 내 `skill` 한 번의 힘. 이 틱에 공격력이 바뀌었으면 그 앞뒤 사이다.
    fn power_of(&self, tick: u32, skill: &Skill, notes: &Notes) -> Option<RangeInclusive<u32>> {
        let (atks, focus) = (self.atks(tick, notes)?, self.focused_on(skill, notes));
        let blow = |atk, focus| skill.blow(atk, self.rules.focused(focus));
        Some(blow(*atks.start(), *focus.start())..=blow(*atks.end(), *focus.end()))
    }

    /// `skill`의 무기에 쌓인 전념. 이 틱에 레벨이 올랐으면 하나 더 쌓인 뒤에 썼을 수도 있다.
    fn focused_on(&self, skill: &Skill, notes: &Notes) -> RangeInclusive<u8> {
        let counts = self.focus.counts();
        let count = counts.get(usize::from(skill.weapon) - 1).copied();
        let count = count.unwrap_or(0);
        let grew = notes.now.map(|now| now.level) != self.stats.map(|stats| stats.level);
        count..=count + u8::from(notes.now.is_some() && grew)
    }

    /// 나에게 효과가 걸리거나 풀렸다.
    pub(super) fn feel(
        &mut self,
        tick: u32,
        heard: Heard,
        view: &View<'_>,
        notes: &Notes,
        out: &mut Findings,
    ) {
        let atk = self.gear.in_slot(slot::MAIN).and_then(|hand| {
            let more = self.rules.gear(hand.item, hand.plus)?;
            Some(more.atk)
        });
        // 세기를 셈하는 동안 나머지 상태를 빌리므로 잠시 꺼내 둔다.
        let mut effects = std::mem::take(&mut self.effects);
        let strengths = |skill: &Skill| {
            if heard.src != self.self_id {
                return self.rules.strengths(skill, view.rebirths_of(heard.src));
            }
            let times = self.boons().power(skill.weapon);
            let strength = |focus| self.rules.strength(skill, focus, atk.unwrap_or(0), times);
            let focus = self.focused_on(skill, notes);
            strength(*focus.start())..=strength(*focus.end())
        };
        let why = Reasons {
            casts: &notes.casts,
            hidden: !view.sees(heard.src),
            entered: false,
            on_boss: false,
            strengths: &strengths,
        };
        // 독의 비는 쓴 사람에게만 걸린다.
        let mine = heard.status != status::RAIN || heard.ms == 0 || heard.src == self.self_id;
        let ok = effects.hear(tick, heard, &why, self.rules);
        self.effects = effects;
        out.check(ok && mine, Violation::BadStatus, || {
            format!("tick {tick}, 나에게 {heard:?}")
        });
        if let Some(weapon) = self.weapon().filter(|_| heard.status == status::HASTE) {
            let every = self.effects.attack_ticks(weapon.attack_ticks, tick);
            self.rhythm.hasten(tick, every);
        }
    }

    /// 내 요청이 받아들여졌다.
    pub(super) fn cooldown(
        &mut self,
        tick: u32,
        id: u8,
        ms: u32,
        notes: &mut Notes,
        out: &mut Findings,
    ) {
        let rules = self.rules;
        let detail = || format!("tick {tick}, {id}번 {ms}ms");
        let fixed = match id {
            SWAP => {
                notes.trade.swapped = true;
                rules.weapons.swap_cooldown_ms
            }
            HP_POTION | MP_POTION => {
                notes.causes.drank[usize::from(id - HP_POTION)] = true;
                notes.trade.drank = notes.causes.drank;
                rules.shop.potion.cooldown_ms
            }
            _ => {
                let Some(skill) = rules.skill(id) else {
                    return out.add(Violation::UnknownKind, detail());
                };
                notes.accepted.push(id);
                notes.causes.spent += skill.mp;
                notes.causes.hp_left = notes.causes.hp_left.or(skill.hp_left);
                if !skill.moves() {
                    self.fought = Some(tick);
                }
                if skill.lasts_ms.is_some() {
                    self.rain = self.power_of(tick, skill, notes);
                }
                let every = rules.cooldown_ms(skill, self.boons().cooldown(skill.weapon).into());
                let ok = self.rhythm.cast(tick, id, ticks(every), self.rest());
                out.check(ok, Violation::TooSoon, detail);
                every
            }
        };
        if let Some((_, ready_at)) = self.ready.iter_mut().find(|(own, _)| *own == id) {
            let was = std::mem::replace(ready_at, tick + ticks(ms));
            out.check(tick >= was, Violation::TooSoon, detail);
        }
        out.check(ms == fixed && !self.dead, Violation::BadCooldown, detail);
    }

    fn rest(&self) -> u32 {
        ticks(self.rules.weapons.skill_rest_ms)
    }

    /// 받아들여진 스킬마다 `SkillFx`가 하나씩 와야 하고, 손에 든 무기의 열린 스킬이어야 한다.
    pub(super) fn check_casts(&self, tick: u32, notes: &Notes, out: &mut Findings) {
        if notes.joining {
            return;
        }
        let mine = notes.casts.iter().filter(|cast| cast.src == self.self_id);
        let shown: Vec<u8> = mine.map(|cast| cast.skill).collect();
        out.check(shown == notes.accepted, Violation::BadCooldown, || {
            format!(
                "tick {tick}, 받아들여진 스킬 {:?}, 보인 스킬 {shown:?}",
                notes.accepted
            )
        });
        // 이동 스킬은 한 칸도 못 가면 거절되므로, 받아들여졌으면 반드시 옮겨진다.
        let mut casts = notes.casts.iter();
        let moved = casts.any(|cast| cast.moves(self.self_id, self.rules));
        out.check(!moved || notes.leapt.is_some(), Violation::BadLeap, || {
            format!("tick {tick}, {:?}에서 이동 스킬을 썼는데 그대로", self.at)
        });
        let level = notes.now.or(self.stats).map_or(0, |stats| stats.level);
        let counts = match &notes.focus {
            Some((counts, _)) => counts,
            None => self.focus.counts(),
        };
        let kind = self.weapon().map(|weapon| weapon.id);
        for skill in notes.accepted.iter().filter_map(|&id| self.rules.skill(id)) {
            let focus = counts.get(usize::from(skill.weapon) - 1).copied();
            let focus = focus.unwrap_or(0);
            let ok = kind == Some(skill.weapon) && self.rules.is_open(skill, level, focus);
            out.check(ok, Violation::WrongSkill, || {
                format!(
                    "tick {tick}, 레벨 {level}, 무기 {kind:?}, 전념 {counts:?}, 내 스킬 {}",
                    skill.id
                )
            });
        }
    }
}
