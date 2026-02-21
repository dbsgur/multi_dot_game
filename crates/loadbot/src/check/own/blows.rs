//! 내가 때리고, 맞고, 스킬을 쓴 것.

use protocol::{ServerMsg, hit_kind, slot, status};

use super::{Notes, Own};
use crate::check::effects::{Heard, Reasons};
use crate::check::vitals::Blow;
use crate::check::{Findings, View, Violation};
use crate::rules::{HP_POTION, MP_POTION, SWAP, Skill, damage, in_town, ticks};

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
            src, amount, kind, ..
        } = msg
        else {
            return;
        };
        let heals = kind == hit_kind::HEAL;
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
            let own = src == self.self_id;
            notes.causes.blows.push(Blow { amount, heals, own });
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
                expected.is_none_or(|wounds| wounds.contains(&u32::from(amount))),
                Violation::WrongDamage,
                || {
                    let def = self.stats.map(|stats| stats.def);
                    let slammed = view.is_slammed(tick, self.at);
                    format!("tick {tick}, 내 방어력 {def:?}, 내려칠 자리 {slammed}, {msg:?}")
                },
            );
        }
    }

    /// 걸려 있거나 이 프레임에 걸리는지. `Status`는 `Hit`보다 뒤에 온다.
    fn is_or_becomes(&self, status: u8, tick: u32, notes: &Notes) -> bool {
        self.effects.has(status, tick) || notes.touched.contains(&self.self_id)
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
            || [src, self.self_id]
                .iter()
                .any(|id| notes.touched.contains(id))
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
        let mut wounds = Vec::new();
        for power in powers {
            let atks = effects.scaled(power, status::ATK_UP, status::ATK_DOWN, tick);
            let least = self.rules.wound(kind, *atks.start(), *defs.end());
            wounds.extend(least..=self.rules.wound(kind, *atks.end(), *defs.start()));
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
            let casts = notes.casts.iter().any(|&(src, _)| src == self.self_id);
            let returned = self.is_or_becomes(status::REFLECT, tick, notes);
            out.check(casts || returned, Violation::BadHit, detail);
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

        if let Some(before) = self.stats
            && let Some((kind, effects)) = view.monster(dst)
            // 끝나자마자 다시 걸린 효과는 그 사이의 세기를 알 수 없다.
            && ![dst, self.self_id].iter().any(|id| notes.touched.contains(id))
        {
            let now = notes.now.unwrap_or(before);
            let defs = effects.scaled(kind.def, status::DEF_UP, status::DEF_DOWN, tick);
            let wounds = damage(before.atk.min(now.atk), *defs.end())
                ..=damage(before.atk.max(now.atk), *defs.start());
            out.check(
                wounds.contains(&u32::from(amount)),
                Violation::WrongDamage,
                || {
                    let atks = (before.atk, now.atk);
                    format!("tick {tick}, 내 공격력 {atks:?}, 방어력 {defs:?}, {msg:?}")
                },
            );
        }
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
        let strength = |skill: &Skill| {
            let focus = self.focus.counts().get(usize::from(skill.weapon) - 1);
            self.rules
                .strength(skill, focus.copied().unwrap_or(0), atk.unwrap_or(0))
        };
        // 이 틱에 레벨이 올랐으면 전념이 쌓이기 전에 걸었는지 뒤에 걸었는지 모른다.
        let grew = notes.now.map(|now| now.level) != self.stats.map(|stats| stats.level);
        let why = Reasons {
            casts: &notes.casts,
            hidden: !view.sees(heard.src),
            entered: false,
            on_boss: false,
            mine: (!grew).then_some((self.self_id, &strength)),
        };
        let ok = self.effects.hear(tick, heard, &why, self.rules);
        out.check(ok, Violation::BadStatus, || {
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
                self.fought = Some(tick);
                let ok = self.rhythm.cast(tick, skill, self.rest());
                out.check(ok, Violation::TooSoon, detail);
                skill.cooldown_ms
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
        let mine = notes.casts.iter().filter(|(src, _)| *src == self.self_id);
        let shown: Vec<u8> = mine.map(|&(_, skill)| skill).collect();
        out.check(shown == notes.accepted, Violation::BadCooldown, || {
            format!(
                "tick {tick}, 받아들여진 스킬 {:?}, 보인 스킬 {shown:?}",
                notes.accepted
            )
        });
        let level = notes.now.or(self.stats).map_or(0, |stats| stats.level);
        let counts = match &notes.focus {
            Some((counts, _)) => counts,
            None => self.focus.counts(),
        };
        let kind = self.weapon().map(|weapon| weapon.id);
        for skill in notes.accepted.iter().filter_map(|&id| self.rules.skill(id)) {
            let focus = counts.get(usize::from(skill.weapon) - 1);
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
