//! 보이는 싸움. 한 프레임 안의 전투 메시지를 서로, 그리고 규칙과 맞춰 본다.

use protocol::{ServerMsg, hit_kind, status};

use super::effects::{Heard, Reasons};
use super::seen::Body;
use super::view::View;
use super::{Findings, Violation};
use crate::rules::{MAX_LEVEL, TICK_MS, distance, ticks};

/// 프레임 하나에서 본 것.
#[derive(Default)]
pub struct Fight {
    order: u8,
    /// 접속하자마자 받는 것은 순서가 따로 있다.
    joining: bool,
    /// 스킬을 쓴 사람과 그 스킬.
    pub casts: Vec<(u16, u8)>,
    /// 이 프레임에 보이게 된 대상.
    pub entered: Vec<u16>,
    /// 이 프레임에 효과가 바뀌는 대상. 그 뒤에 때리고 맞은 것도 `Hit`이 `Status`보다 먼저 온다.
    touched: Vec<u16>,
    /// 체력이 0이 된 `Hit`을 받았고 아직 `Death`가 오지 않은 대상.
    fallen: Vec<u16>,
    /// 그때 보이지 않던 사람이 쓴 스킬.
    distant: Vec<(u16, u8)>,
    /// 보이는 대상에게 무언가를 한 쪽.
    sources: Vec<u16>,
}

impl Fight {
    pub fn new(msgs: &[ServerMsg]) -> Self {
        Self {
            touched: touched(msgs).collect(),
            ..Self::default()
        }
    }

    /// 같은 틱에 생긴 일은 정해진 순서로만 온다.
    pub fn check_order(&mut self, tick: u32, msg: &ServerMsg, out: &mut Findings) {
        let order = match msg {
            ServerMsg::Welcome { .. } => {
                self.joining = true;
                return;
            }
            ServerMsg::Weapon { .. } => 0,
            ServerMsg::SkillFx { .. } | ServerMsg::Teleport { .. } | ServerMsg::Slam { .. } => 1,
            ServerMsg::Hit { .. } => 2,
            // 막 보이게 된 대상에게 걸려 있던 것은 `Enter*` 바로 뒤에 온다.
            ServerMsg::Status { id, .. } if self.entered.contains(id) => return,
            ServerMsg::Status { .. } => 3,
            ServerMsg::Death { .. } => 4,
            ServerMsg::Reward { .. } => 5,
            ServerMsg::LevelUp { .. } => 6,
            ServerMsg::Inventory { .. } => 7,
            ServerMsg::Loot { .. } | ServerMsg::AutoSold { .. } | ServerMsg::Enhanced { .. } => 8,
            ServerMsg::Focus { .. } | ServerMsg::Boss { .. } | ServerMsg::BossPoints { .. } => 9,
            ServerMsg::Stats { .. } => 10,
            _ => return,
        };
        if self.joining {
            return;
        }
        // 이 둘은 한 틱에 한 번만 온다.
        let twice = matches!(order, 7 | 10) && self.order == order;
        out.check(
            order >= self.order && !twice,
            Violation::CombatOrder,
            || format!("tick {tick}, {msg:?}"),
        );
        self.order = self.order.max(order);
    }
}

/// 효과가 바뀐 대상들.
pub fn touched(msgs: &[ServerMsg]) -> impl Iterator<Item = u16> {
    msgs.iter().filter_map(|msg| match msg {
        ServerMsg::Status { id, .. } => Some(*id),
        _ => None,
    })
}

impl View<'_> {
    pub(super) fn skill_fx(
        &mut self,
        tick: u32,
        src: u16,
        skill: u8,
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        fight.casts.push((src, skill));
        if !self.sees(src) {
            fight.distant.push((src, skill));
        }
        let Some(skill) = self.rules.skill(skill) else {
            return out.add(Violation::UnknownKind, format!("tick {tick}, 스킬 {skill}"));
        };
        let rules = self.rules;
        let Some(seen) = self.seen.get_mut(&src) else {
            return;
        };
        let Body::Player(person) = &mut seen.body else {
            return out.add(
                Violation::WrongSkill,
                format!("tick {tick}, 몬스터 {src}의 스킬 {}", skill.id),
            );
        };
        // 전념은 남에게 보이지 않는다.
        let weapon = rules.weapon_of(person.item).map(|weapon| weapon.id);
        let open = rules.is_open(skill, person.level, None);
        out.check(
            weapon == Some(skill.weapon) && open,
            Violation::WrongSkill,
            || {
                let (level, item) = (person.level, person.item);
                format!(
                    "tick {tick}, id {src}, 레벨 {level}, 무기 {item}, 스킬 {}",
                    skill.id
                )
            },
        );
        let rest = ticks(rules.weapons.skill_rest_ms);
        out.check(
            person.rhythm.cast(tick, skill, rest),
            Violation::TooSoon,
            || format!("tick {tick}, id {src}, 스킬 {}", skill.id),
        );
        out.check(seen.fallen.is_none(), Violation::BadHit, || {
            format!("tick {tick}, 죽은 {src}의 스킬 {}", skill.id)
        });
    }

    pub(super) fn hit(
        &mut self,
        tick: u32,
        msg: &ServerMsg,
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        let &ServerMsg::Hit {
            src,
            dst,
            amount,
            kind,
            hp_pct,
        } = msg
        else {
            return;
        };
        let detail = || format!("tick {tick}, {msg:?}");
        if self.sees(dst) {
            fight.sources.push(src);
            if hp_pct == 0 {
                fight.fallen.push(dst);
            }
        }
        out.check(
            self.sees(dst) || self.sees(src),
            Violation::UnseenCombat,
            detail,
        );
        let heals = kind == hit_kind::HEAL;
        let from_monster = self.seen.get(&src).is_some_and(|s| !s.body.is_player());
        let to_monster = self.seen.get(&dst).is_some_and(|s| !s.body.is_player());
        let to_player = self.is_self(dst) || (self.sees(dst) && !to_monster);
        let by_player = self.is_self(src) || (self.sees(src) && !from_monster);
        let duel = !heals && by_player && to_player;
        let shielded = kind != hit_kind::BLOCKED || !to_monster;
        out.check(
            kind <= hit_kind::BLOCKED && (amount > 0 || heals) && !duel && shielded,
            Violation::BadHit,
            detail,
        );
        out.check(
            hp_pct <= 100 && !(hp_pct == 0 && (heals || kind == hit_kind::BLOCKED)),
            Violation::BadHp,
            detail,
        );
        self.check_attacker(tick, msg, fight, out);
        self.count_damage(tick, msg, out);
    }

    /// 때린 쪽이 그때 그렇게 때릴 수 있었는지.
    fn check_attacker(&mut self, tick: u32, msg: &ServerMsg, fight: &Fight, out: &mut Findings) {
        let &ServerMsg::Hit { src, dst, kind, .. } = msg else {
            return;
        };
        let detail = || format!("tick {tick}, {msg:?}");
        if self.dead.get(&src).is_some_and(|&died| tick > died) {
            return out.add(Violation::BadHit, detail());
        }
        let rules = self.rules;
        let has_poison = match self.seen.get(&dst) {
            Some(seen) => seen.effects.hurts_over_time(tick),
            None => true,
        };
        out.check(
            kind != hit_kind::OVER_TIME || has_poison,
            Violation::BadStatus,
            detail,
        );
        let Some(seen) = self.seen.get_mut(&src) else {
            return;
        };
        match &mut seen.body {
            Body::Player(person) => {
                // 지속 피해는 건 사람이 쓰러진 뒤에도 이어진다.
                let rises = seen.fallen.is_none_or(|fell| tick <= fell);
                out.check(
                    rises || kind == hit_kind::OVER_TIME,
                    Violation::BadHit,
                    detail,
                );
                if kind == hit_kind::NORMAL {
                    let every = rules
                        .weapon_of(person.item)
                        .map_or(0, |weapon| weapon.attack_ticks);
                    let every = seen.effects.attack_ticks(every, tick);
                    let rest = ticks(rules.weapons.skill_rest_ms);
                    let ok = person.rhythm.strike(tick, every, rest);
                    out.check(ok, Violation::TooSoon, detail);
                }
                let casts = fight.casts.iter().any(|&(caster, _)| caster == src);
                // 스킬 없이 온 스킬 피해는 되돌려준 것뿐이다.
                let returned =
                    seen.effects.has(status::REFLECT, tick) || fight.touched.contains(&src);
                out.check(
                    kind != hit_kind::SKILL || casts || returned,
                    Violation::BadHit,
                    detail,
                );
            }
            Body::Monster(beast) if kind != hit_kind::HEAL => {
                out.check(
                    !seen.effects.is_helpless(tick),
                    Violation::HeldAttack,
                    detail,
                );
                let boss = beast.kind.is_some_and(|kind| rules.is_boss(kind));
                // 보스는 내려치기로 한 틱에 여럿을 때린다.
                out.check(
                    boss || tick >= beast.attack_from,
                    Violation::TooSoon,
                    detail,
                );
                beast.attack_from = tick + beast.kind.map_or(0, |kind| kind.attack_ticks);
            }
            Body::Monster(_) => {}
        }
    }

    /// 맞은 쪽의 체력을 셈한다.
    fn count_damage(&mut self, tick: u32, msg: &ServerMsg, out: &mut Findings) {
        let &ServerMsg::Hit {
            dst,
            amount,
            kind,
            hp_pct,
            ..
        } = msg
        else {
            return;
        };
        let rules = self.rules;
        let Some(seen) = self.seen.get_mut(&dst) else {
            return;
        };
        out.check(seen.fallen.is_none(), Violation::BadHit, || {
            format!("tick {tick}, 이미 죽은 대상, {msg:?}")
        });
        if let Body::Monster(beast) = &mut seen.body
            && let Some(kind_of) = beast.kind.filter(|kind| !rules.is_boss(kind))
        {
            let heals = kind == hit_kind::HEAL;
            let expected = beast.hp.map(|left| {
                let left = match heals {
                    true => (left + u32::from(amount)).min(kind_of.hp),
                    false => left.saturating_sub(amount.into()),
                };
                (left, (left * 100 / kind_of.hp) as u8)
            });
            // 퍼센트로 줄이며 버린 만큼은 다를 수 있다.
            let differs = expected.is_some_and(|(_, pct)| pct.abs_diff(hp_pct) > 2);
            let rises = hp_pct > seen.hp_pct;
            out.check(
                !differs && (hp_pct == seen.hp_pct || rises == heals),
                Violation::BadHp,
                || format!("tick {tick}, 몬스터 체력 {}% 다음에 {msg:?}", seen.hp_pct),
            );
            beast.hp = match hp_pct {
                100 => Some(kind_of.hp),
                _ => expected.filter(|_| !differs).map(|(left, _)| left),
            };
        }
        (seen.hp_pct, seen.changed) = (hp_pct, tick);
    }

    pub(super) fn status(
        &mut self,
        tick: u32,
        id: u16,
        heard: Heard,
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        let detail = || format!("tick {tick}, id {id}, {heard:?}");
        out.check(self.sees(id), Violation::UnseenCombat, detail);
        fight.sources.push(heard.src);
        let why = Reasons {
            casts: &fight.casts,
            hidden: !self.sees(heard.src),
            entered: fight.entered.contains(&id),
            on_boss: self
                .monster(id)
                .is_some_and(|(kind, _)| self.rules.is_boss(kind)),
            mine: None,
        };
        let rules = self.rules;
        let Some(seen) = self.seen.get_mut(&id) else {
            return;
        };
        let ok = seen.effects.hear(tick, heard, &why, rules);
        out.check(ok, Violation::BadStatus, detail);
        if let Body::Player(person) = &mut seen.body
            && heard.status == status::HASTE
            && let Some(weapon) = rules.weapon_of(person.item)
        {
            let every = seen.effects.attack_ticks(weapon.attack_ticks, tick);
            person.rhythm.hasten(tick, every);
        }
    }

    pub(super) fn death(&mut self, tick: u32, id: u16, fight: &mut Fight, out: &mut Findings) {
        let mut known = true;
        match self.seen.get_mut(&id) {
            Some(seen) if seen.body.is_player() => {
                known = seen.fallen.replace(tick).is_none();
                (seen.hp_pct, seen.changed) = (0, tick);
                seen.effects.clear();
            }
            Some(_) => {
                self.seen.remove(&id);
                self.dead.insert(id, tick);
            }
            None => known = self.is_self(id),
        }
        out.check(known, Violation::UnknownDeath, || {
            format!("tick {tick}, id {id}")
        });
        match fight.fallen.iter().position(|&fallen| fallen == id) {
            Some(at) => _ = fight.fallen.swap_remove(at),
            None => out.check(!known, Violation::DeathMismatch, || {
                format!("tick {tick}, id {id}, 체력이 0이 된 적 없음")
            }),
        }
    }

    pub(super) fn level_up(&mut self, tick: u32, id: u16, level: u8, out: &mut Findings) {
        if self.is_self(id) {
            return;
        }
        let Some(seen) = self.seen.get_mut(&id) else {
            return out.add(
                Violation::UnseenCombat,
                format!("tick {tick}, id {id}, 레벨 {level}"),
            );
        };
        seen.changed = tick;
        if let Body::Player(person) = &mut seen.body {
            let before = std::mem::replace(&mut person.level, level);
            out.check(
                level > before && level <= MAX_LEVEL,
                Violation::LostProgress,
                || format!("tick {tick}, id {id}, 레벨 {before} → {level}"),
            );
        }
    }

    pub(super) fn weapon(&mut self, tick: u32, id: u16, item: u8, out: &mut Findings) {
        if self.is_self(id) {
            return;
        }
        let Some(seen) = self.seen.get_mut(&id) else {
            return out.add(
                Violation::UnseenCombat,
                format!("tick {tick}, id {id}, 무기 {item}"),
            );
        };
        seen.changed = tick;
        if let Body::Player(person) = &mut seen.body {
            person.item = item;
            let level = person.level;
            self.check_hand(tick, id, item, level, out);
        }
    }

    /// 손에는 레벨에 맞는 무기만 들 수 있다.
    pub(super) fn check_hand(&self, tick: u32, id: u16, item: u8, level: u8, out: &mut Findings) {
        let gear = self.rules.item(item);
        out.check(
            gear.is_some_and(|gear| gear.weapon.is_some() && gear.level <= level),
            Violation::UnknownKind,
            || format!("tick {tick}, id {id}, 레벨 {level}, 손에 든 장비 {item}"),
        );
    }

    /// 프레임이 끝난 뒤에도 짝을 찾지 못한 것을 알린다.
    pub(super) fn settle_fight(&self, tick: u32, fight: Fight, out: &mut Findings) {
        for id in fight.fallen {
            out.add(
                Violation::DeathMismatch,
                format!("tick {tick}, id {id}, 체력이 0인데 Death가 없음"),
            );
        }
        for (src, skill) in fight.distant {
            out.check(
                fight.sources.contains(&src),
                Violation::UnseenCombat,
                || format!("tick {tick}, 보이지 않는 {src}의 스킬 {skill}"),
            );
        }
    }

    pub(super) fn check_slam(&self, tick: u32, msg: &ServerMsg, out: &mut Findings) {
        let &ServerMsg::Slam { radius, ms, .. } = msg else {
            return;
        };
        let rules = &self.rules.boss;
        let ok = u32::from(ms) == rules.slam_warning_ticks * TICK_MS && radius <= rules.slam_radius;
        out.check(ok, Violation::BadBoss, || format!("tick {tick}, {msg:?}"));
    }

    /// 모두에게 1초마다 오는 보스의 상태가 화면의 보스와 같은지 본다.
    pub(super) fn boss_state(&self, tick: u32, msg: &ServerMsg, out: &mut Findings) {
        let &ServerMsg::Boss {
            id,
            x,
            y,
            hp,
            max_hp,
            ..
        } = msg
        else {
            return;
        };
        let rules = &self.rules.boss;
        let mut ok = (1..=max_hp).contains(&hp)
            && rules.hp_fits(max_hp, u16::MAX.into())
            && distance((x, y), rules.altar()) <= rules.roam_radius;
        if let Some(seen) = self.seen.get(&id) {
            let percent = (u64::from(hp) * 100 / u64::from(max_hp.max(1))).max(1);
            ok &= !seen.body.is_player()
                && u64::from(seen.hp_pct) == percent
                // 이번 틱의 걸음은 뒤에 온다.
                && (self.lossy || distance(seen.at, (x, y)) <= 1);
        }
        out.check(ok, Violation::BadBoss, || {
            let shown = self.seen.get(&id).map(|seen| (seen.at, seen.hp_pct));
            format!("tick {tick}, 화면의 (자리, 체력%) {shown:?}, {msg:?}")
        });
    }
}

#[cfg(test)]
mod tests;
