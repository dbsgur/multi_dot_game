//! 내가 청한 환생. 서버와 같은 차례로 답을 셈해 온 답과 맞춘다.

use protocol::{reject, slot};
use tokio::time::Instant;

use super::{Notes, Own};
use crate::check::vitals::OwnStats;
use crate::check::{Findings, Violation};
use crate::map::Pos;
use crate::rules::{Life, Wish, first_town, in_town, zone_at};

/// 답을 기다리는 환생 요청 하나.
#[derive(Debug, Clone, Copy)]
pub struct Hope {
    pub wish: Wish,
    pub sent: Instant,
}

impl Own<'_> {
    /// `boon`과 `weapon`으로 환생을 청한다.
    pub(super) fn hope(&mut self, boon: u8, weapon: u8) {
        self.hopes.push_back(Hope {
            wish: Wish { boon, weapon },
            sent: Instant::now(),
        });
    }

    /// 이 프레임의 답을 보낸 순서대로 요청과 짝짓고, 환생했으면 새 삶의 처음 값을 돌려준다.
    ///
    /// 요청은 틱이 시작되기 전에 처리되므로 `stood`와 `before`, 곧 앞 프레임까지의 나로 답이 정해진다.
    pub(super) fn answer_hopes(
        &mut self,
        tick: u32,
        stood: Pos,
        before: OwnStats,
        notes: &mut Notes,
        out: &mut Findings,
    ) -> OwnStats {
        let mut me = before;
        while let Some(&Hope { wish, .. }) = self.hopes.front() {
            let life = Life {
                level: me.level,
                in_town: in_town(stood),
                boons: self.gear.boons(),
                items: self.gear.items(),
            };
            let answer = self.rules.reborn(wish, &life);
            let mut rejects = notes.rejects.iter();
            match answer {
                Ok((boons, items)) => {
                    if let Some(told) = notes.reborn.take() {
                        let listed = notes.trade.inventory.as_deref().unwrap_or_default();
                        self.gear.reborn(boons, items, listed);
                        self.focus.reborn();
                        me = self.first_values(me);
                        self.check_reborn(tick, told, (before, me), notes, out);
                        check_return(tick, stood, notes.landed.take(), out);
                    } else if let Some(at) = rejects.position(only_for_rebirth) {
                        let code = notes.rejects.remove(at);
                        let wrong = format!("tick {tick}, 할 수 있는 {wish:?}를 {code}번 거절");
                        out.add(Violation::BadRebirth, wrong);
                    } else {
                        break;
                    }
                }
                Err(expected) => {
                    let mut exactly = rejects.clone();
                    let Some(at) = exactly
                        .position(|&code| code == expected)
                        .or_else(|| rejects.position(only_for_rebirth))
                    else {
                        break;
                    };
                    let code = notes.rejects.remove(at);
                    out.check(code == expected, Violation::BadRebirth, || {
                        format!("tick {tick}, {wish:?}의 거절이 {expected}번이 아니라 {code}번")
                    });
                }
            }
            self.hopes.pop_front();
        }
        if let Some(told) = notes.reborn {
            let wrong = format!("tick {tick}, 할 수 없는 환생 {told:?}, {before:?}");
            out.add(Violation::BadRebirth, wrong);
        }
        // 은혜는 환생할 때만, 고른 것 하나만 는다.
        if let Some(boons) = notes.boons {
            let expected = *self.gear.boons();
            out.check(
                boons == expected && me != before,
                Violation::BadBoons,
                || format!("tick {tick}, {boons:?}, 있어야 할 것 {expected:?}"),
            );
            self.gear.believe(boons);
        }
        me
    }

    /// 1레벨이고 체력과 마력이 가득하다. 나머지는 그대로다.
    fn first_values(&self, me: OwnStats) -> OwnStats {
        let ability = self.rules.ability(1, self.gear.items(), self.gear.boons());
        let (max_hp, max_mp) = ability.map_or((me.max_hp, me.max_mp), |a| (a.max_hp, a.max_mp));
        OwnStats {
            level: 1,
            exp: 0,
            hp: max_hp,
            max_hp,
            mp: max_mp,
            max_mp,
            ..me
        }
    }

    /// 환생하면 함께 와야 하는 것과 오지 않아야 하는 것.
    fn check_reborn(
        &self,
        tick: u32,
        (rebirths, step_ms): (u16, u16),
        (before, after): (OwnStats, OwnStats),
        notes: &Notes,
        out: &mut Findings,
    ) {
        let boons = self.gear.boons();
        let all = notes.now.is_some()
            && notes.boons.is_some()
            && notes.focus.is_some()
            && notes.trade.inventory.is_some();
        let hand = self.gear.in_slot(slot::MAIN).map(|stack| stack.item);
        let told = (rebirths, Some(step_ms)) == (boons.total(), self.rules.step_ms(boons.speed));
        // 손에 든 것의 종류와 보이는 체력은 달라졌을 때만 알린다.
        let armed = notes.armed == (notes.hand != hand);
        let healed = notes.healed == (before.hp_pct() != after.hp_pct());
        out.check(
            all && told && armed && healed,
            Violation::BadRebirth,
            || {
                format!(
                    "tick {tick}, 환생 {rebirths}번 {step_ms}ms, {boons:?}, 다 왔는지 {all}, \
                 Weapon {} (손 {:?} → {hand:?}), 회복 {} ({}%에서)",
                    notes.armed,
                    notes.hand,
                    notes.healed,
                    before.hp_pct()
                )
            },
        );
    }
}

/// 처음 마을이 아닌 곳(`stood`)에서 환생하면 그리로 옮겨지고, 이미 거기 있으면 그대로다.
fn check_return(tick: u32, stood: Pos, landed: Option<Pos>, out: &mut Findings) {
    let home = first_town();
    let stays = zone_at(stood).is_some_and(|zone| zone.id == home.id);
    let ok = match landed {
        Some(at) => !stays && home.wakes(at),
        None => stays,
    };
    out.check(ok, Violation::BadRebirth, || {
        format!("tick {tick}, {stood:?}에서 환생해 {landed:?}로 옮겨짐")
    });
}

/// 환생을 기다리는 동안에는 환생의 답일 수밖에 없는 거절. 그동안 거래는 하지 않는다.
/// 나머지는 앞서 쓴 스킬의 답일 수도 있다.
fn only_for_rebirth(code: &u8) -> bool {
    matches!(
        *code,
        reject::LEVEL_TOO_LOW | reject::MAX_BOON | reject::INVENTORY_FULL
    )
}
