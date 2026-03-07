//! 나에게만 오는 것과 내가 한 일이 규칙으로 설명되는지 본다.

mod blows;
mod ledger;

use protocol::{ClientMsg, ServerMsg, boss_state, channel, slot};
use tokio::time::Instant;

use super::effects::{Effects, Heard};
use super::fight::touched;
use super::focus::Focus;
use super::gear::{Gear, Trade};
use super::rhythm::Rhythm;
use super::social::Blocks;
use super::view::View;
use super::vitals::{Causes, OwnStats};
use super::{Findings, Violation};
use crate::map::Pos;
use crate::rules::{
    CALM_TICKS, EffectKind, HP_POTION, MP_POTION, Rules, SWAP, Weapon, distance, in_town, ticks,
};

pub struct Own<'a> {
    rules: &'a Rules,
    self_id: u16,
    at: Pos,
    stats: Option<OwnStats>,
    dead: bool,
    /// 마지막으로 맞은 tick과 마지막으로 때리거나 스킬을 쓴 tick.
    hurt: Option<u32>,
    fought: Option<u32>,
    /// 손에 든 무기의 item id.
    hand: u8,
    effects: Effects,
    rhythm: Rhythm,
    gear: Gear,
    focus: Focus,
    blocks: Blocks,
    /// 보스와 함께 싸운 점수.
    points: u8,
    /// 마지막으로 점수를 얻은 tick.
    scored: Option<u32>,
    /// 물약 두 가지와 무기 교체를 다시 할 수 있는 때.
    ready: [(u8, u32); 3],
}

/// 프레임 하나를 읽으며 모은 것.
#[derive(Default)]
struct Notes {
    joining: bool,
    /// 이 프레임의 마지막 `Stats`.
    now: Option<OwnStats>,
    causes: Causes,
    trade: Trade,
    /// 보이는 모두가 쓴 스킬.
    casts: Vec<(u16, u8)>,
    /// `Cooldown`으로 받아들여진 내 스킬.
    accepted: Vec<u8>,
    struck: bool,
    /// 이 프레임에 효과가 바뀐 대상. 때린 것과 무엇이 먼저인지 모른다.
    touched: Vec<u16>,
    /// 받은 보상: 경험치, 골드, 도왔는지.
    rewards: Vec<(u32, u32, bool)>,
    /// 이 프레임에 가장 많았던 보스 점수.
    points: u8,
    /// 보스 점수를 잃었는지와, 나에게만 보이는 안내를 받았는지.
    lost_points: bool,
    told: bool,
    focus: Option<(Vec<u8>, u16)>,
    rejects: Vec<u8>,
}

impl<'a> Own<'a> {
    pub fn new(rules: &'a Rules) -> Self {
        Self {
            rules,
            self_id: 0,
            at: (0, 0),
            stats: None,
            dead: false,
            hurt: None,
            fought: None,
            hand: 0,
            effects: Effects::default(),
            rhythm: Rhythm::default(),
            gear: Gear::default(),
            focus: Focus::default(),
            blocks: Blocks::default(),
            points: 0,
            scored: None,
            ready: [SWAP, HP_POTION, MP_POTION].map(|id| (id, 0)),
        }
    }

    /// `Stats`를 받기 전에는 `None`.
    pub fn stats(&self) -> Option<&OwnStats> {
        self.stats.as_ref()
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    pub fn gear(&self) -> &Gear {
        &self.gear
    }

    pub fn blocks(&self) -> &Blocks {
        &self.blocks
    }

    /// 무기 번호 순서로 쌓인 전념.
    pub fn focus(&self) -> &[u8] {
        self.focus.counts()
    }

    /// 손에 든 무기의 item id.
    pub fn hand(&self) -> u8 {
        self.hand
    }

    /// 손에 든 무기의 종류.
    pub fn weapon(&self) -> Option<&'a Weapon> {
        self.rules.weapon_of(self.hand)
    }

    pub fn has(&self, status: u8, tick: u32) -> bool {
        self.effects.has(status, tick)
    }

    /// 싸운 지 얼마 되지 않아 장비를 바꿀 수 없는지. 때린 것뿐 아니라 맞은 것도 싸운 것이다.
    pub fn is_fighting(&self, tick: u32) -> bool {
        let last = self.hurt.max(self.fought);
        last.is_some_and(|last| tick < last + CALM_TICKS)
    }

    /// 보내기 직전에 부른다. 이 요청이 바꿀 것을 답이 왔을 때 맞춰 본다.
    pub fn asked(&mut self, msg: &ClientMsg) {
        match msg {
            ClientMsg::Buy { .. }
            | ClientMsg::Sell { .. }
            | ClientMsg::Enhance { .. }
            | ClientMsg::Equip { .. }
            | ClientMsg::Unequip { .. } => self.gear.asked(msg),
            ClientMsg::Block { name, on } => self.blocks.asked(name, *on),
            _ => {}
        }
    }

    /// `since`보다 먼저 보냈는데 아직 답이 없는 거래나 차단을 그만 기다리고 돌려준다.
    pub fn give_up_waiting(&mut self, since: Instant) -> Option<String> {
        if self.gear.deal().is_some_and(|deal| deal.sent < since) {
            let deal = self.gear.forget_deal();
            return deal.map(|deal| format!("{:?}", deal.msg));
        }
        if self.blocks.waiting_since().is_some_and(|sent| sent < since) {
            self.blocks.forget_request();
            return Some("Block".into());
        }
        None
    }

    /// 스트림으로 온 프레임 하나. `view`는 이 프레임을 받기 전의 화면이다.
    pub fn frame(&mut self, tick: u32, msgs: &[ServerMsg], view: &View<'_>, out: &mut Findings) {
        let was_dead = self.dead;
        let mut notes = Notes {
            joining: matches!(msgs.first(), Some(ServerMsg::Welcome { .. })),
            now: msgs.iter().rev().find_map(OwnStats::heard),
            points: self.points,
            touched: touched(msgs).collect(),
            ..Notes::default()
        };
        notes.causes.in_town = in_town(self.at);
        // 마력을 채워 준 것은 스킬로만 알 수 있어, 보이지 않는 사람이 썼으면 모른다.
        notes.causes.mana = view.is_crowded();
        notes.causes.calm = self.hurt.is_none_or(|hurt| tick >= hurt + CALM_TICKS);
        if notes.joining || self.stats.is_none() {
            self.check_greeting(msgs, out);
        }
        for msg in msgs {
            self.message(tick, msg, view, &mut notes, out);
        }
        self.check_casts(tick, &notes, out);
        out.check(!notes.lost_points || notes.told, Violation::BadBoss, || {
            format!("tick {tick}, 안내 없이 보스 점수를 잃음")
        });
        if notes.joining {
            self.start(msgs, out);
        } else if let Some(before) = self.stats {
            self.explain(tick, before, was_dead, notes, out);
            for msg in msgs {
                self.check_limits(msg, out);
            }
        }
        if self.dead {
            self.gear.forget_deal();
        }
    }

    fn message(
        &mut self,
        tick: u32,
        msg: &ServerMsg,
        view: &View<'_>,
        notes: &mut Notes,
        out: &mut Findings,
    ) {
        let me = self.self_id;
        match *msg {
            ServerMsg::Welcome { self_id, x, y, .. } => {
                (self.self_id, self.at) = (self_id, (x, y));
            }
            ServerMsg::StepAck { x, y, ok, .. } => {
                out.check(!(ok && self.dead), Violation::HeldMove, || {
                    format!("tick {tick}, 죽은 내가 걸음")
                });
                self.at = (x, y);
                notes.causes.in_town |= in_town(self.at);
            }
            ServerMsg::Weapon { id, item } if id == me => self.hand = item,
            ServerMsg::SkillFx { src, skill, .. } => {
                notes.casts.push((src, skill));
                let skill = self.rules.skill(skill);
                notes.causes.mana |= skill.is_some_and(|skill| skill.has(EffectKind::Mana));
            }
            ServerMsg::Teleport { id, x, y } if id == me => {
                self.at = (x, y);
                notes.causes.revived = std::mem::take(&mut self.dead);
                out.check(
                    !notes.causes.revived || in_town(self.at),
                    Violation::BadLeap,
                    || format!("tick {tick}, {:?}에서 부활", self.at),
                );
            }
            ServerMsg::Hit { src, dst, .. } => {
                if dst == me {
                    self.take_blow(tick, msg, view, notes, out);
                }
                if src == me {
                    self.land_blow(tick, msg, view, notes, out);
                }
            }
            ServerMsg::Status {
                id,
                status,
                value,
                ms,
                src,
            } => {
                if id == me {
                    let heard = Heard {
                        status,
                        value,
                        ms,
                        src,
                    };
                    self.feel(tick, heard, view, notes, out);
                }
            }
            ServerMsg::Death { id } if id == me => {
                out.check(
                    !std::mem::replace(&mut self.dead, true),
                    Violation::UnknownDeath,
                    || format!("tick {tick}, 이미 죽은 나"),
                );
                notes.causes.died = true;
                self.effects.clear();
            }
            ServerMsg::Reward { exp, gold, help } => {
                notes.causes.exp += exp;
                notes.trade.gold += gold;
                notes.rewards.push((exp, gold, help));
            }
            ServerMsg::LevelUp { id, level } if id == me => notes.causes.level_up = Some(level),
            ServerMsg::Cooldown { skill, ms } if !notes.joining => {
                self.cooldown(tick, skill, ms, notes, out);
            }
            ServerMsg::Cooldown { skill, ms } => {
                if let Some(entry) = self.ready.iter_mut().find(|(id, _)| *id == skill) {
                    entry.1 = tick + ticks(ms);
                }
            }
            ServerMsg::Inventory { ref items } => notes.trade.inventory = Some(items.clone()),
            ServerMsg::Loot { .. } | ServerMsg::AutoSold { .. } => {
                notes.trade.finds.push(msg.clone());
            }
            ServerMsg::Enhanced { uid, ok, plus } => notes.trade.enhanced = Some((uid, ok, plus)),
            ServerMsg::Focus { ref counts, band } => notes.focus = Some((counts.clone(), band)),
            ServerMsg::BossPoints { points, need } => {
                notes.lost_points |= points == 0;
                // 오랫동안 아무도 싸우지 않으면 점수를 잃는다.
                let rested = |at| tick >= at + self.rules.boss.reset_ticks;
                let next = match points {
                    0 => view.may_start_over(tick) && self.scored.is_none_or(rested),
                    _ => points == self.points + 1,
                };
                let ok = (next || notes.joining)
                    && points <= need
                    && need == self.rules.boss.points_needed;
                out.check(ok, Violation::BadBoss, || {
                    let (before, scored) = (self.points, self.scored);
                    format!("tick {tick}, {scored:?}에 얻은 {before}점 다음에 {msg:?}")
                });
                self.points = points;
                self.scored = (points > 0 && !notes.joining).then_some(tick);
                notes.points = notes.points.max(points);
            }
            // 보스가 없어지면 점수도 없어진다.
            ServerMsg::Boss { state, .. } if state == boss_state::WAITING => {
                (self.points, self.scored) = (0, None);
            }
            ServerMsg::Slam { .. } => {
                let away = distance(self.at, self.rules.boss.altar());
                out.check(
                    view.boss().is_some() || away <= self.rules.boss.slam_reach(),
                    Violation::BadBoss,
                    || format!("tick {tick}, 제단에서 {away}칸, 보이지 않는 보스의 {msg:?}"),
                );
            }
            ServerMsg::Blocked { ref names } if !notes.joining => {
                self.blocks.told(tick, names, out);
            }
            ServerMsg::Chat {
                channel, ref name, ..
            } => {
                notes.told |= channel == channel::SYSTEM;
                self.blocks.chat(tick, channel, name, out);
            }
            ServerMsg::Reject { code } => notes.rejects.push(code),
            _ => {}
        }
    }

    /// 접속하자마자 받은 것으로 시작한다. 그 앞을 모르니 규칙에 맞는지만 본다.
    fn start(&mut self, msgs: &[ServerMsg], out: &mut Findings) {
        let rules = self.rules;
        self.stats = msgs.iter().rev().find_map(OwnStats::heard);
        let level = self.stats.map_or(1, |stats| stats.level);
        for msg in msgs {
            match msg {
                ServerMsg::Inventory { items } => self.gear.start(items, level, rules, out),
                ServerMsg::Focus { counts, band } => {
                    self.focus.start(counts, *band, level, rules, out);
                }
                ServerMsg::Blocked { names } => self.blocks.start(names),
                _ => {}
            }
        }
        self.hand = self.gear.in_slot(slot::MAIN).map_or(0, |stack| stack.item);
        for msg in msgs {
            self.check_limits(msg, out);
        }
    }

    /// 접속하면 정해진 순서로 온다. 브라우저는 이 다섯으로 화면을 시작한다.
    fn check_greeting(&self, msgs: &[ServerMsg], out: &mut Findings) {
        let ok = match msgs {
            [ServerMsg::Kick { .. }, ..] => true,
            [
                ServerMsg::Welcome { .. },
                ServerMsg::Stats { .. },
                ServerMsg::Inventory { .. },
                ServerMsg::Focus { .. },
                ServerMsg::Blocked { .. },
                ..,
            ] => self.stats.is_none(),
            _ => false,
        };
        out.check(ok, Violation::WelcomeOrder, || {
            format!("{:?}", msgs.iter().take(5).collect::<Vec<_>>())
        });
    }
}

#[cfg(test)]
mod tests;
