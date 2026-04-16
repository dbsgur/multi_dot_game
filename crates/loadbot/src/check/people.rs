//! 보이는 사람의 레벨, 무기, 낀 장비, 겉모습, 환생. 무기와 레벨은 한 틱에 함께 바뀌므로 프레임이 끝난 뒤에 견준다.

use protocol::ServerMsg;

use super::fight::Fight;
use super::seen::{Body, Person, Seen};
use super::view::View;
use super::{Findings, Violation};
use crate::map::Pos;
use crate::rules::{MAX_LEVEL, Part, first_town, zone_at};

impl<'a> View<'a> {
    /// 보이는 사람. 나이거나 보이지 않으면 `None`이고, 보이지 않는 사람의 소식은 위반이다.
    fn person(
        &mut self,
        tick: u32,
        id: u16,
        news: impl FnOnce() -> String,
        out: &mut Findings,
    ) -> Option<&mut Seen<'a>> {
        if self.is_self(id) {
            return None;
        }
        let seen = self.seen.get_mut(&id);
        out.check(seen.is_some(), Violation::UnseenCombat, || {
            format!("tick {tick}, id {id}, {}", news())
        });
        seen
    }

    /// 환생한 횟수. 보이지 않는 사람이면 모르므로 가장 많이 한 것으로 본다.
    pub(super) fn rebirths_of(&self, id: u16) -> u16 {
        match self.seen.get(&id).map(|seen| &seen.body) {
            Some(Body::Player(person)) => person.rebirths,
            _ => u16::MAX,
        }
    }

    pub(super) fn check_entered(&self, id: u16, person: &Person, out: &mut Findings) {
        let Person {
            level,
            rebirths,
            step_ms,
            look,
            ..
        } = *person;
        out.check(
            (1..=MAX_LEVEL).contains(&level),
            Violation::LostProgress,
            || format!("id {id}, 레벨 {level}"),
        );
        // 이동 은혜도 환생해야 고른다.
        let speed = self.rules.speed_of(step_ms);
        out.check(
            speed.is_some_and(|speed| speed <= rebirths),
            Violation::BadBoons,
            || format!("id {id}, 환생 {rebirths}번에 한 칸 {step_ms}ms"),
        );
        out.check(self.rules.looks.allows(look), Violation::BadLook, || {
            format!("id {id}, 겉모습 {look:#x}")
        });
    }

    pub(super) fn level_up(&mut self, tick: u32, id: u16, level: u8, out: &mut Findings) {
        let news = || format!("레벨 {level}");
        let Some(seen) = self.person(tick, id, news, out) else {
            return;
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

    pub(super) fn weapon(
        &mut self,
        tick: u32,
        id: u16,
        (item, plus): (u8, u16),
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        let news = || format!("무기 {item} +{plus}");
        let Some(seen) = self.person(tick, id, news, out) else {
            return;
        };
        seen.changed = tick;
        if let Body::Player(person) = &mut seen.body {
            (person.item, person.plus) = (item, plus);
            if !fight.armed.contains(&id) {
                fight.armed.push(id);
            }
        }
    }

    /// 낀 갑옷과 장신구는 달라질 때만 알린다. 낄 수 있는 것인지는 프레임이 끝난 뒤에 본다.
    pub(super) fn dress(
        &mut self,
        tick: u32,
        id: u16,
        dress: (u8, u8),
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        let news = || format!("낀 장비 {dress:?}");
        let Some(seen) = self.person(tick, id, news, out) else {
            return;
        };
        seen.changed = tick;
        let Body::Player(person) = &mut seen.body else {
            return out.add(Violation::WrongDress, format!("tick {tick}, 몬스터 {id}"));
        };
        let before = std::mem::replace(&mut person.dress, dress);
        out.check(dress != before, Violation::WrongDress, || {
            format!("tick {tick}, id {id}, 그대로 {dress:?}인데 알림")
        });
        if !fight.armed.contains(&id) {
            fight.armed.push(id);
        }
    }

    /// 겉모습은 고를 수 있는 것으로, 달라질 때만 알린다.
    pub(super) fn look(&mut self, tick: u32, id: u16, look: u32, out: &mut Findings) {
        let allowed = self.rules.looks.allows(look);
        let news = || format!("겉모습 {look:#x}");
        let Some(seen) = self.person(tick, id, news, out) else {
            return;
        };
        seen.changed = tick;
        let Body::Player(person) = &mut seen.body else {
            return out.add(Violation::BadLook, format!("tick {tick}, 몬스터 {id}"));
        };
        let before = std::mem::replace(&mut person.look, look);
        out.check(allowed && look != before, Violation::BadLook, || {
            format!("tick {tick}, id {id}, 겉모습 {before:#x} → {look:#x}")
        });
    }

    /// 30레벨이던 사람이 1레벨이 되고, 걸음은 많아야 한 단계 빨라진다. 어디에 서 있었든 된다.
    pub(super) fn reborn(
        &mut self,
        tick: u32,
        msg: &ServerMsg,
        fight: &mut Fight,
        out: &mut Findings,
    ) {
        let &ServerMsg::Reborn {
            id,
            rebirths,
            step_ms,
        } = msg
        else {
            return;
        };
        let rules = self.rules;
        let Some(seen) = self.person(tick, id, || format!("{msg:?}"), out) else {
            return;
        };
        (seen.changed, seen.reborn) = (tick, tick);
        let at = seen.at;
        let Body::Player(person) = &mut seen.body else {
            return out.add(Violation::BadRebirth, format!("tick {tick}, 몬스터 {id}"));
        };
        let quicker = match (rules.speed_of(person.step_ms), rules.speed_of(step_ms)) {
            (Some(before), Some(now)) => (before..=before + 1).contains(&now),
            _ => false,
        };
        let ok =
            person.level == MAX_LEVEL && rebirths == person.rebirths.saturating_add(1) && quicker;
        out.check(ok, Violation::BadRebirth, || {
            let before = (person.level, person.rebirths, person.step_ms);
            format!("tick {tick}, {at:?}, (레벨, 환생, 걸음) {before:?} 다음에 {msg:?}")
        });
        (person.level, person.rebirths, person.step_ms) = (1, rebirths, step_ms);
        fight.armed.push(id);
        fight.reborn.push(id);
    }

    /// 손에는 레벨에 맞는 무기만(환생한 사람은 무엇이든), 강화할 수 있는 데까지만 올려 들 수 있고,
    /// 몸에는 레벨에 맞는 갑옷과 장신구를 제 칸에만 낀다. 환생하면 체력이 가득 찬 채 처음 마을에 있다.
    pub(super) fn settle_people(&self, tick: u32, fight: &Fight, out: &mut Findings) {
        for id in &fight.armed {
            let Some(Body::Player(person)) = self.seen.get(id).map(|seen| &seen.body) else {
                continue;
            };
            let gear = self.rules.item(person.item);
            let strong = |level: u8| level <= person.level || person.rebirths > 0;
            let fits = gear.is_some_and(|gear| gear.weapon.is_some() && strong(gear.level));
            let ok = fits && person.plus <= self.rules.shop.enhance.max;
            out.check(ok, Violation::UnknownKind, || {
                let (level, item, plus) = (person.level, person.item, person.plus);
                format!("tick {tick}, id {id}, 레벨 {level}, 손에 든 장비 {item} +{plus}")
            });
            let worn = [
                (person.dress.0, Part::Armor),
                (person.dress.1, Part::Accessory),
            ];
            let fits = |&(item, part): &(u8, Part)| {
                let gear = self.rules.item(item);
                item == 0 || gear.is_some_and(|gear| gear.part == part && strong(gear.level))
            };
            out.check(worn.iter().all(fits), Violation::WrongDress, || {
                let (level, dress) = (person.level, person.dress);
                format!("tick {tick}, id {id}, 레벨 {level}, 낀 갑옷과 장신구 {dress:?}")
            });
        }
        for id in &fight.reborn {
            let Some(seen) = self.seen.get(id) else {
                continue;
            };
            let is_back = self.lossy || by_first_town(seen.at);
            out.check(seen.hp_pct == 100 && is_back, Violation::BadRebirth, || {
                let (at, hp_pct) = (seen.at, seen.hp_pct);
                format!("tick {tick}, id {id}, 환생했는데 {at:?}에 체력 {hp_pct}%")
            });
        }
    }
}

/// 처음 마을 안이거나, 거기서 이 틱에 걸어 나올 수 있는 데(가장 빠른 사람은 두 칸)인지.
fn by_first_town(at: Pos) -> bool {
    let home = first_town().id;
    let near =
        |(dx, dy): (i16, i16)| zone_at((at.0 + dx, at.1 + dy)).is_some_and(|zone| zone.id == home);
    let reach = |dx: i16| (-2..=2).map(move |dy: i16| (dx, dy));
    let mut steps = (-2..=2).flat_map(reach);
    steps.any(|(dx, dy)| dx.abs() + dy.abs() <= 2 && near((dx, dy)))
}

#[cfg(test)]
mod tests;
