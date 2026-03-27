use protocol::ServerMsg;

use crate::data::floor;
use crate::data::monster::{Kind, Share};
use crate::events::{Audience, Who};
use crate::growth::{MAX_LEVEL, exp_of};
use crate::world::World;

/// 몬스터 하나를 함께 잡은 한 사람.
#[derive(Debug, PartialEq)]
struct Part {
    /// 플레이어의 번호.
    id: u16,
    /// 받을 몫. 0~1.
    share: f64,
    /// 때린 몫보다 큰, 도운 몫을 받는지.
    help: bool,
}

/// 함께 잡은 사람마다의 몫. `damage`는 [`crate::monster::Monster::damage`]이고 `helpers`는
/// 도움 표시로 도운 사람의 번호다. 접속을 끊은 사람은 빼고 넘긴다.
/// 식은 `docs/weapons.md`의 "보상 나누기"에 있다.
fn split(rules: &Share, kind: &Kind, damage: &[(u16, u32)], helpers: &[u16]) -> Vec<Part> {
    // (번호, 실제로 깎은 체력, 도왔는지). 때리면서 도운 사람도 한 번만 센다.
    let mut all: Vec<(u16, u32, bool)> = Vec::new();
    for &(id, dealt) in damage.iter().filter(|(_, dealt)| *dealt > 0) {
        all.push((id, dealt, helpers.contains(&id)));
    }
    for &id in helpers {
        if !all.iter().any(|&(own, ..)| own == id) {
            all.push((id, 0, true));
        }
    }

    let together = match all.len() {
        1 => 1.0,
        _ => rules.together,
    };
    let helped = rules.help_min.min(rules.together / all.len() as f64);
    let touching_helps = kind.zone.rank() <= rules.touch_zone.rank();
    let part = |(id, dealt, help)| {
        let fought = together * f64::from(dealt) / f64::from(kind.hp);
        let least = match help || touching_helps {
            true => helped,
            false => 0.0,
        };
        Part {
            id,
            share: fought.max(least).min(1.0),
            help: help && helped > fought,
        }
    };
    all.into_iter().map(part).collect()
}

/// `whole`에서 `share`만큼(반올림, 0.5는 올린다).
fn portion(whole: u32, share: f64) -> u32 {
    floor(f64::from(whole) * share + 0.5)
}

impl World {
    /// 몬스터를 함께 잡은 사람 가운데 아직 접속해 있는 모두에게 경험치, 골드, 장비를 준다.
    pub(crate) fn pay_out(&mut self, kind: &Kind, damage: Vec<(u16, u32)>, helpers: &[u16]) {
        let here = |id: u16| self.slot(id).is_some();
        let damage: Vec<_> = damage.into_iter().filter(|&(id, _)| here(id)).collect();
        let helpers: Vec<_> = helpers.iter().copied().filter(|&id| here(id)).collect();
        for part in split(&self.data.share, kind, &damage, &helpers) {
            if part.share > 0.0
                && let Some(slot) = self.slot(part.id)
            {
                self.pay_share(slot, kind, &part);
            }
        }
    }

    /// 한 사람의 몫. 내 레벨보다 너무 높은 몬스터는 정해진 차이까지만 쳐준다.
    fn pay_share(&mut self, slot: u16, kind: &Kind, part: &Part) {
        // 이 보상으로 레벨이 올라도 잡을 때의 레벨로 계산한다.
        let level = self.player(slot).level + self.data.share.level_gap;
        let level = level.min(kind.level);
        // 바깥 땅은 더 주지만 환생한 만큼까지만 준다. 센 사람을 따라가도 제 몫보다 빨리 크지 않는다.
        let percent = kind.reward.min(self.player(slot).boons.body_percent());
        let grown = |whole: u32| (whole * percent + 50) / 100;
        let exp = portion(grown(exp_of(level)), part.share).max(1);
        let gold = u32::from(level) + self.rng.below(usize::from(level) + 1) as u32;
        let item = self.roll_drop(slot, kind.zone, level, part.share);
        self.reward(slot, exp, portion(grown(gold), part.share), part.help);
        if let Some(item) = item {
            self.give_item(slot, item);
        }
    }

    /// 경험치와 골드를 준다. 가장 높은 레벨에는 경험치가 쌓이지 않는다.
    pub(crate) fn reward(&mut self, slot: u16, exp: u32, gold: u32, help: bool) {
        let now = self.tick;
        let player = self.player_mut(slot);
        let exp = match player.level {
            MAX_LEVEL => 0,
            _ => exp,
        };
        if exp == 0 && gold == 0 {
            return;
        }
        let before = (player.hp, player.hp_pct());
        player.earn(gold);
        let leveled = player.gain_exp(exp, now);
        let (id, level) = (player.id, player.level);
        self.events
            .push(Audience::Only(slot), ServerMsg::Reward { exp, gold, help });
        if leveled {
            self.show_recovery(slot, slot, before);
            self.events.push(
                Audience::seeing(Who::Player(slot)),
                ServerMsg::LevelUp { id, level },
            );
        }
    }
}

#[cfg(test)]
mod tests;
