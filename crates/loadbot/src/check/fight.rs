//! 보이는 싸움. 한 프레임 안의 전투 메시지를 서로, 그리고 규칙과 맞춰 본다.

mod missed;

use protocol::{ServerMsg, hit_kind, status};

use super::boss::BossTurn;
use super::effects::{Heard, Reasons};
use super::seen::Body;
use super::strike::{Cast, Striker, Strikes};
use super::view::View;
use super::{Findings, Violation};
use crate::map::Pos;
use crate::rules::ticks;

/// 체력이 떨어지는 스킬을 쓰기 전에 이만큼(%)은 있었으면 반드시 떨어진다. 장비를 갈아입으며
/// 버린 소수점까지 셈해 넉넉히 잡았다.
const SURELY_FALLS: u8 = 12;
/// 그 스킬을 쓰고 남는 체력(%).
const LEFT_OVER: u8 = 10;

/// 한 틱에 한 번만 오는 것의 차례.
const INVENTORY: u8 = 8;
const STATS: u8 = 11;

/// 프레임 하나에서 본 것.
#[derive(Default)]
pub struct Fight {
    order: u8,
    /// 접속하자마자 받는 것은 순서가 따로 있다.
    pub joining: bool,
    pub boss: BossTurn,
    pub casts: Vec<Cast>,
    /// 이 프레임에 보이게 된 대상.
    pub entered: Vec<u16>,
    /// 레벨이나 무기가 바뀐 사람과 환생한 사람. 프레임이 끝난 뒤에 견준다.
    pub armed: Vec<u16>,
    pub reborn: Vec<u16>,
    /// 이 프레임에 바뀌는 (대상, 효과). 그 뒤에 때리고 맞은 것도 `Hit`이 `Status`보다 먼저 온다.
    touched: Vec<(u16, u8)>,
    strikes: Strikes,
    /// 이 프레임에 옮겨진 대상과 그 앞의 자리.
    leapt: Vec<(u16, Pos)>,
    /// 누군가는 맞아야 하는 스킬을 쓴 사람.
    aimed: Vec<u16>,
    /// 체력이 떨어져야 하는데 아직 `Hit`이 오지 않은 사람.
    falling: Vec<u16>,
    /// 체력이 0이 된 `Hit`을 받았고 아직 `Death`가 오지 않은 대상.
    fallen: Vec<u16>,
    /// 그때 보이지 않던 사람이 쓴 스킬.
    distant: Vec<Cast>,
    /// 보이는 대상에게 무언가를 한 쪽.
    sources: Vec<u16>,
}

impl Fight {
    pub fn new(msgs: &[ServerMsg]) -> Self {
        Self {
            touched: touched(msgs).collect(),
            strikes: Strikes::new(msgs),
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
            ServerMsg::Reborn { .. } => 0,
            ServerMsg::Weapon { .. } | ServerMsg::Look { .. } | ServerMsg::Gear { .. } => 1,
            ServerMsg::SkillFx { .. } | ServerMsg::Teleport { .. } | ServerMsg::Slam { .. } => 2,
            ServerMsg::Hit { .. } => 3,
            // 막 보이게 된 대상에게 걸려 있던 것은 `Enter*` 바로 뒤에 온다.
            ServerMsg::Status { id, .. } if self.entered.contains(id) => return,
            ServerMsg::Status { .. } => 4,
            ServerMsg::Death { .. } => 5,
            ServerMsg::Reward { .. } => 6,
            ServerMsg::LevelUp { .. } => 7,
            ServerMsg::Inventory { .. } => INVENTORY,
            ServerMsg::Loot { .. } | ServerMsg::AutoSold { .. } | ServerMsg::Enhanced { .. } => 9,
            ServerMsg::Focus { .. }
            | ServerMsg::Boons { .. }
            | ServerMsg::Boss { .. }
            | ServerMsg::BossPoints { .. } => 10,
            ServerMsg::Stats { .. } => STATS,
            _ => return,
        };
        if self.joining {
            return;
        }
        // 이 둘은 한 틱에 한 번만 온다.
        let twice = matches!(order, INVENTORY | STATS) && self.order == order;
        out.check(
            order >= self.order && !twice,
            Violation::CombatOrder,
            || format!("tick {tick}, {msg:?}"),
        );
        self.order = self.order.max(order);
    }
}

/// 바뀐 (대상, 효과)들.
pub fn touched(msgs: &[ServerMsg]) -> impl Iterator<Item = (u16, u8)> {
    msgs.iter().filter_map(|msg| match msg {
        ServerMsg::Status { id, status, .. } => Some((*id, *status)),
        _ => None,
    })
}

impl View<'_> {
    pub(super) fn skill_fx(
        &mut self,
        tick: u32,
        cast: Cast,
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        fight.casts.push(cast);
        let src = cast.src;
        let Some(skill) = self.rules.skill(cast.skill) else {
            return out.add(Violation::UnknownKind, format!("tick {tick}, {cast:?}"));
        };
        if !self.sees(src) {
            return fight.distant.push(cast);
        }
        let (rules, slack) = (self.rules, self.slack(src));
        let Some(seen) = self.seen.get_mut(&src) else {
            return;
        };
        let Body::Player(person) = &mut seen.body else {
            return out.add(
                Violation::WrongSkill,
                format!("tick {tick}, 몬스터의 {cast:?}"),
            );
        };
        if skill.always_strikes() {
            fight.aimed.push(src);
        }
        // 전념과 은혜는 남에게 보이지 않아 환생한 횟수로 짐작한다.
        let weapon = rules.weapon_of(person.item).map(|weapon| weapon.id);
        let open = rules.is_open(skill, person.level, rules.most_focus(person.rebirths));
        out.check(
            weapon == Some(skill.weapon) && open,
            Violation::WrongSkill,
            || {
                let (level, item, rebirths) = (person.level, person.item, person.rebirths);
                format!("tick {tick}, 레벨 {level}, 무기 {item}, 환생 {rebirths}번, {cast:?}")
            },
        );
        let every = ticks(rules.cooldown_ms(skill, person.rebirths));
        let rest = ticks(rules.weapons.skill_rest_ms);
        out.check(
            person.rhythm.cast(tick, skill.id, every, rest),
            Violation::TooSoon,
            || format!("tick {tick}, {cast:?}"),
        );
        // 걸은 것은 그 틱의 싸움보다 먼저이지만 프레임의 끝에 온다.
        let near = skill.aims_at(seen.at, cast.on, slack + seen.body.strides());
        out.check(seen.fallen.is_none() && near, Violation::BadHit, || {
            let dead = seen.fallen.is_some();
            format!("tick {tick}, {:?}에서, 죽음 {dead}, {cast:?}", seen.at)
        });
        if skill.hp_left.is_some() && seen.hp_pct >= SURELY_FALLS {
            fight.falling.push(src);
        }
        if skill.strikes_around() {
            let foes = self.sure_foes(|at| skill.reaches(cast.on, cast.on, at, 0));
            fight.strikes.expect(src, foes);
        } else if skill.strikes_its_spot() {
            fight
                .strikes
                .expect(src, self.sure_foes(|at| at == cast.on));
        }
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
            // 여러 번 때리는 스킬은 쓰러진 뒤에도 남은 횟수만큼 0%로 온다.
            if hp_pct == 0 && !fight.fallen.contains(&dst) {
                fight.fallen.push(dst);
            }
        }
        // 살아 있는 보스가 맞은 것은 때린 사람이 보일 때만 온다. 모두가 한 보스를 때리기 때문이다.
        let on_boss = self.is_boss(dst);
        out.check(
            self.sees(src) || self.sees(dst) && (!on_boss || hp_pct == 0),
            Violation::UnseenCombat,
            detail,
        );
        out.check(!fight.boss.shown, Violation::BadBoss, || {
            format!("tick {tick}, 보스의 체력을 알린 뒤에 {msg:?}")
        });
        if on_boss {
            self.boss_hit(tick, msg, fight, out);
        }
        let heals = kind == hit_kind::HEAL;
        let from_monster = self.seen.get(&src).is_some_and(|s| !s.body.is_player());
        let to_monster = self.seen.get(&dst).is_some_and(|s| !s.body.is_player());
        let to_player = self.is_self(dst) || (self.sees(dst) && !to_monster);
        let by_player = self.is_self(src) || (self.sees(src) && !from_monster);
        // 필살기의 값으로 제 체력을 깎는 것 말고는 사람이 사람을 때리지 않는다.
        let pays = src == dst && kind == hit_kind::OVER_TIME && self.pays_with_hp(src, fight);
        let duel = !heals && by_player && to_player && !pays;
        let shielded = kind != hit_kind::BLOCKED || !to_monster;
        out.check(
            kind <= hit_kind::BLOCKED && (amount > 0 || heals) && !duel && shielded,
            Violation::BadHit,
            detail,
        );
        if pays {
            fight.falling.retain(|&id| id != src);
        }
        out.check(
            hp_pct <= 100
                && !(hp_pct == 0 && (heals || kind == hit_kind::BLOCKED || pays))
                && !(pays && hp_pct > LEFT_OVER),
            Violation::BadHp,
            detail,
        );
        self.check_attacker(tick, msg, fight, out);
        self.count_damage(tick, msg, out);
    }

    /// `id`가 이 프레임에 체력을 떨어뜨리는 스킬을 썼는지.
    fn pays_with_hp(&self, id: u16, fight: &Fight) -> bool {
        let mut mine = fight.casts.iter().filter(|cast| cast.src == id);
        mine.any(|cast| {
            let skill = self.rules.skill(cast.skill);
            skill.is_some_and(|skill| skill.hp_left.is_some())
        })
    }

    /// 때린 쪽이 그때 그렇게 때릴 수 있었는지.
    fn check_attacker(
        &mut self,
        tick: u32,
        msg: &ServerMsg,
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        let &ServerMsg::Hit { src, dst, kind, .. } = msg else {
            return;
        };
        let detail = || format!("tick {tick}, {msg:?}");
        if self.dead.get(&src).is_some_and(|&died| tick > died) {
            return out.add(Violation::BadHit, detail());
        }
        let rules = self.rules;
        let struck = self.seen.get(&dst);
        let has_poison = struck.is_none_or(|seen| seen.effects.hurts_over_time(tick));
        out.check(
            kind != hit_kind::OVER_TIME || has_poison || src == dst,
            Violation::BadStatus,
            detail,
        );
        let (at, slack) = (struck.map(|seen| seen.at), self.slack(dst));
        let on_boss = self.is_boss(dst);
        let strides = self.seen.get(&src).map_or(1, |seen| seen.body.strides());
        let stepped = strides + self.slack(src);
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
                if kind == hit_kind::SKILL {
                    let leapt = fight.leapt.iter().find(|&&(id, _)| id == src);
                    let striker = Striker {
                        id: src,
                        at: seen.at,
                        rained_at: leapt.map_or(seen.at, |&(_, from)| from),
                        effects: &seen.effects,
                        casts: &fight.casts,
                        may_reflect: fight.touched.contains(&(src, status::REFLECT)),
                        slack,
                        stepped,
                    };
                    let sources = fight.strikes.sources(tick, &striker, dst, at, rules);
                    let nth = fight.strikes.land(src, dst);
                    out.check(nth <= sources.most(), Violation::BadHit, || {
                        let from = striker.at;
                        format!("tick {tick}, {from:?}에서 {at:?}에 {nth}번째, {msg:?}")
                    });
                    // 살아 있는 보스가 맞은 것은 때린 사람이 보일 때만 오므로 셀 수 없다.
                    if !on_boss {
                        fight.strikes.owe(src, dst, &sources);
                    }
                }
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
                    true => (left + amount).min(kind_of.hp),
                    false => left.saturating_sub(amount),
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
        // 독의 비는 쓴 사람에게만 걸린다.
        out.check(
            heard.status != status::RAIN || heard.ms == 0 || heard.src == id,
            Violation::BadStatus,
            detail,
        );
        fight.sources.push(heard.src);
        let (rules, rebirths) = (self.rules, self.rebirths_of(heard.src));
        let why = Reasons {
            casts: &fight.casts,
            hidden: !self.sees(heard.src),
            entered: fight.entered.contains(&id),
            on_boss: self.is_boss(id),
            strengths: &|skill| rules.strengths(skill, rebirths),
        };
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

    /// 프레임이 끝난 뒤에도 짝을 찾지 못한 것을 알린다.
    pub(super) fn settle_fight(&self, tick: u32, fight: Fight, out: &mut Findings) {
        self.settle_boss(tick, &fight, out);
        self.settle_people(tick, &fight, out);
        self.settle_missed(tick, &fight, out);
        for src in fight.aimed {
            out.check(fight.strikes.has_landed(src), Violation::BadHit, || {
                format!("tick {tick}, {src}의 스킬에 아무도 맞지 않음")
            });
        }
        for id in fight.falling {
            out.add(
                Violation::BadHp,
                format!("tick {tick}, {id}의 체력이 떨어지지 않음"),
            );
        }
        for id in fight.fallen {
            out.add(
                Violation::DeathMismatch,
                format!("tick {tick}, id {id}, 체력이 0인데 Death가 없음"),
            );
        }
        for cast in fight.distant {
            out.check(
                fight.sources.contains(&cast.src),
                Violation::UnseenCombat,
                || format!("tick {tick}, 보이지 않는 사람의 {cast:?}"),
            );
        }
    }
}

#[cfg(test)]
mod tests;
