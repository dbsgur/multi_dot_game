//! 나에게만 오는 것과 내가 한 일이 규칙으로 설명되는지 본다.

mod blows;
mod ledger;
mod look;
mod rebirth;
mod travel;

use std::collections::{HashSet, VecDeque};
use std::ops::RangeInclusive;

use protocol::{ClientMsg, ServerMsg, boss_state, channel, slot, status};
use tokio::time::Instant;

use super::effects::{Effects, Heard};
use super::fight::touched;
use super::focus::Focus;
use super::gear::{Gear, Trade};
use super::rhythm::Rhythm;
use super::social::Blocks;
use super::strike::{Cast, Strikes};
use super::view::View;
use super::vitals::{Causes, OwnStats};
use super::{Findings, Violation};
use crate::map::{Pos, between};
use crate::rules::{
    Boons, CALM_TICKS, EffectKind, HP_POTION, MP_POTION, Rules, SWAP, Skill, Visited, Weapon,
    distance, home_of, in_town, ticks,
};
use look::Wear;
use rebirth::Hope;
use travel::Trip;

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
    /// 싸우기 시작한 뒤(빠졌다가 돌아온 것도 시작이다)의 첫 점수와, 마지막 점수를 얻은 tick.
    began: Option<Start>,
    scored: Option<u32>,
    /// 물약 두 가지와 무기 교체를 다시 할 수 있는 때.
    ready: [(u8, u32); 3],
    /// 내린 독의 비의 힘. 쓴 순간에 정해진다.
    rain: Option<RangeInclusive<u32>>,
    /// 답을 기다리는 환생과 이동, 겉모습 요청. 보낸 순서다.
    hopes: VecDeque<Hope>,
    trips: VecDeque<Trip>,
    wears: VecDeque<Wear>,
    look: u32,
    /// 겉모습이 마지막으로 바뀐 tick.
    looked: Option<u32>,
    /// 남들에게 보이는, 내가 낀 갑옷과 장신구의 item id. 마지막으로 바뀐 tick.
    dress: (u8, u8),
    dressed: Option<u32>,
    /// 가 본 안전지대.
    visited: Visited,
    /// 마지막으로 다른 안전지대로 건너온 tick.
    travelled: Option<u32>,
    /// 마지막으로 보낸 걸음과 답을 받은 걸음의 번호.
    stepped: u16,
    acked: u16,
    /// 내가 때린 적이 있는 몬스터.
    bitten: HashSet<u16>,
}

/// 보스와 싸우기 시작한 때.
#[derive(Clone, Copy)]
struct Start {
    tick: u32,
    /// 보이던 보스의 체력(%)과, 그 틱이 끝났을 때의 것. 같은 틱에 남이 먼저 때려 절반 아래였을 수 있다.
    hp_pct: Option<u8>,
    left: Option<u8>,
    /// 빠졌다가 돌아온 것이다.
    again: bool,
    /// 그때 이미 환생한 적이 있었다.
    reborn: bool,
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
    casts: Vec<Cast>,
    strikes: Strikes,
    /// 이 틱에 내 비가 내리는지와, 이 틱에 옮겨지기 전의 내 자리.
    raining: bool,
    leapt: Option<Pos>,
    /// 살아 있는데 뛰어들지 않고 옮겨진 자리. 이동이나 환생이어야 한다.
    landed: Option<Pos>,
    /// 이 틱에 걸었는지와, 걷거나 옮겨져 디딘 자리.
    walked: bool,
    trod: Vec<Pos>,
    visited: Vec<Visited>,
    /// `Cooldown`으로 받아들여진 내 스킬.
    accepted: Vec<u8>,
    struck: bool,
    /// 이 프레임에 바뀐 (대상, 효과). 때린 것과 무엇이 먼저인지 모른다.
    touched: Vec<(u16, u8)>,
    /// 받은 보상: 경험치, 골드, 도왔는지.
    rewards: Vec<(u32, u32, bool)>,
    /// 이 프레임에 가장 많았던 보스 점수와, 이 프레임 앞에 싸우기 시작한 tick.
    points: u8,
    began: Option<Start>,
    /// 이 틱이 끝났을 때 보이는 보스의 체력(%).
    boss_left: Option<u8>,
    /// 내가 때렸고 이 프레임에 쓰러진, 보스가 아닌 몬스터의 종류.
    slain: Vec<u8>,
    /// 이 프레임에 보스가 쓰러졌다.
    felled: bool,
    /// 보스 점수를 잃었는지와, 나에게만 보이는 안내를 받았는지.
    lost_points: bool,
    told: bool,
    focus: Option<(Vec<u8>, u16)>,
    rejects: Vec<u8>,
    /// 바뀌었다고 알려 온 내 겉모습과, 내가 낀 갑옷과 장신구.
    looks: Vec<u32>,
    dresses: Vec<(u8, u8)>,
    /// 내가 환생한 뒤의 (횟수, 한 칸 가는 시간).
    reborn: Option<(u16, u16)>,
    boons: Option<Boons>,
    /// 이 프레임 앞에 손에 들고 있던 것.
    hand: Option<u8>,
    /// 내 `Weapon`이 왔는지와, 내가 나를 채운 `Hit`이 왔는지.
    armed: bool,
    healed: bool,
}

impl Notes {
    /// 이 프레임에 `id`에게 걸리거나 풀린 효과가 있는지. 독의 비는 아무것도 바꾸지 않는다.
    fn is_touched(&self, id: u16) -> bool {
        let changes = |&(on, status): &(u16, u8)| on == id && status != status::RAIN;
        self.touched.iter().any(changes)
    }
}

/// 이 프레임의 일이 모두 끝났을 때 보이는 보스의 체력(%). 달라졌으면 틱의 끝에 `Hit`으로 알려 온다.
fn boss_left(msgs: &[ServerMsg], view: &View<'_>) -> Option<u8> {
    let (boss, _) = view.boss()?;
    let heard = msgs.iter().rev().find_map(|msg| match *msg {
        ServerMsg::Hit { dst, hp_pct, .. } if dst == boss => Some(hp_pct),
        _ => None,
    });
    heard.or(view.boss_hp())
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
            began: None,
            scored: None,
            ready: [SWAP, HP_POTION, MP_POTION].map(|id| (id, 0)),
            rain: None,
            hopes: VecDeque::new(),
            trips: VecDeque::new(),
            wears: VecDeque::new(),
            look: 0,
            looked: None,
            dress: (0, 0),
            dressed: None,
            visited: Visited(1),
            travelled: None,
            stepped: 0,
            acked: 0,
            bitten: HashSet::new(),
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

    /// `weapon`번 무기로 싸워도 이번 구간의 전념이 이어지는지.
    pub fn keeps_focus(&self, weapon: u8) -> bool {
        self.focus.keeps(weapon, self.boons().kinds_at_once())
    }

    /// 손에 든 무기의 item id.
    pub fn hand(&self) -> u8 {
        self.hand
    }

    /// 손에 든 무기의 종류.
    pub fn weapon(&self) -> Option<&'a Weapon> {
        self.rules.weapon_of(self.hand)
    }

    /// 고른 은혜.
    pub fn boons(&self) -> &Boons {
        self.gear.boons()
    }

    /// 한 칸 가는 시간.
    pub fn step_ms(&self) -> u16 {
        let speeds = [self.boons().speed, 0];
        let mut known = speeds.iter().filter_map(|&speed| self.rules.step_ms(speed));
        known.next().unwrap_or(u16::MAX)
    }

    /// 답을 기다리는 거래나 환생, 이동, 겉모습 바꾸기가 있는지.
    pub fn is_waiting(&self) -> bool {
        let asked = [
            self.hopes.is_empty(),
            self.trips.is_empty(),
            self.wears.is_empty(),
        ];
        self.gear.deal().is_some() || asked != [true; 3]
    }

    /// 마지막으로 다른 안전지대로 건너온 tick.
    pub fn travelled(&self) -> Option<u32> {
        self.travelled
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
            | ClientMsg::Unequip { .. }
            | ClientMsg::Swap { .. } => self.gear.asked(msg),
            &ClientMsg::Rebirth { boon, weapon } => self.hope(boon, weapon),
            &ClientMsg::Travel { zone } => self.embark(zone),
            &ClientMsg::Look { look } => self.ask_look(look),
            &ClientMsg::Step { seq, .. } => self.stepped = seq,
            ClientMsg::Block { name, on } => self.blocks.asked(name, *on),
            _ => {}
        }
    }

    /// `since`보다 먼저 보냈는데 아직 답이 없는 요청을 그만 기다리고 돌려준다.
    pub fn give_up_waiting(&mut self, since: Instant) -> Option<String> {
        if self.gear.deal().is_some_and(|deal| deal.sent < since) {
            let deal = self.gear.forget_deal();
            return deal.map(|deal| format!("{:?}", deal.msg));
        }
        if self.hopes.front().is_some_and(|hope| hope.sent < since) {
            let hope = self.hopes.pop_front();
            return hope.map(|hope| format!("{:?}", hope.wish));
        }
        if self.trips.front().is_some_and(|trip| trip.sent < since) {
            let trip = self.trips.pop_front();
            return trip.map(|trip| format!("Travel {}", trip.zone));
        }
        if self.wears.front().is_some_and(|wear| wear.sent < since) {
            let wear = self.wears.pop_front();
            return wear.map(|wear| format!("Look {:#x}", wear.look));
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
        let stood = self.at;
        let mut notes = Notes {
            joining: matches!(msgs.first(), Some(ServerMsg::Welcome { .. })),
            now: msgs.iter().rev().find_map(OwnStats::heard),
            points: self.points,
            began: self.began,
            boss_left: boss_left(msgs, view),
            hand: self.gear.in_slot(slot::MAIN).map(|stack| stack.item),
            touched: touched(msgs).collect(),
            strikes: Strikes::new(msgs),
            ..Notes::default()
        };
        notes.causes.in_town = in_town(self.at);
        // 마력을 채워 준 것은 스킬로만 알 수 있어, 보이지 않는 사람이 썼으면 모른다.
        notes.causes.mana = view.is_crowded();
        notes.causes.calm = self.hurt.is_none_or(|hurt| tick >= hurt + CALM_TICKS);
        if notes.joining || self.stats.is_none() {
            self.check_greeting(msgs, out);
        }
        self.expect_rain(tick, view, &mut notes);
        for msg in msgs {
            self.message(tick, msg, view, &mut notes, out);
        }
        self.check_casts(tick, &notes, out);
        self.check_missed(tick, view, &mut notes, out);
        out.check(!notes.lost_points || notes.told, Violation::BadBoss, || {
            format!("tick {tick}, 안내 없이 보스 점수를 잃음")
        });
        if notes.joining {
            self.start(msgs, out);
        } else if let Some(before) = self.stats {
            self.answer_looks(tick, &mut notes, out);
            let before = self.answer_hopes(tick, stood, before, &mut notes, out);
            self.answer_trips(tick, stood, &mut notes, out);
            out.check(notes.landed.is_none(), Violation::BadLeap, || {
                format!("tick {tick}, 까닭 없이 {stood:?} → {:?}", self.at)
            });
            self.follow_visits(tick, &notes, out);
            let dresses = std::mem::take(&mut notes.dresses);
            self.explain(tick, before, was_dead, notes, out);
            self.follow_dress(tick, &dresses, out);
            for msg in msgs {
                self.check_limits(msg, out);
            }
        }
        // 마을에 들어오면 비가 그친다. 들어온 틱에는 아직 알리지 않았을 수 있다.
        let sheltered = in_town(stood) && in_town(self.at);
        let wet = sheltered && self.effects.has(status::RAIN, tick);
        out.check(!wet, Violation::BadStatus, || {
            format!("tick {tick}, 마을 안 {:?}에서 독의 비", self.at)
        });
        if self.dead {
            self.gear.forget_deal();
            self.hopes.clear();
            self.trips.clear();
            self.wears.clear();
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
            ServerMsg::StepAck { seq, x, y, ok } => {
                out.check(!(ok && self.dead), Violation::HeldMove, || {
                    format!("tick {tick}, 죽은 내가 걸음")
                });
                (self.at, self.acked) = ((x, y), seq);
                notes.walked |= ok;
                notes.trod.push(self.at);
                notes.causes.in_town |= in_town(self.at);
            }
            ServerMsg::Weapon { id, item, .. } if id == me => {
                (self.hand, notes.armed) = (item, true)
            }
            ServerMsg::Look { id, look } if id == me => notes.looks.push(look),
            ServerMsg::Gear {
                id,
                armor,
                accessory,
            } if id == me => notes.dresses.push((armor, accessory)),
            ServerMsg::Reborn {
                id,
                rebirths,
                step_ms,
            } if id == me => {
                let twice = notes.reborn.replace((rebirths, step_ms)).is_some();
                out.check(!twice, Violation::BadRebirth, || {
                    format!("tick {tick}, 한 틱에 두 번 환생")
                });
            }
            ServerMsg::Boons { .. } => {
                notes.boons = Boons::heard(msg);
                let ok = notes
                    .boons
                    .is_some_and(|boons| self.rules.boons_fit(&boons));
                out.check(ok, Violation::BadBoons, || format!("tick {tick}, {msg:?}"));
            }
            ServerMsg::SkillFx { src, skill, x, y } => {
                let cast = Cast {
                    src,
                    skill,
                    on: (x, y),
                };
                notes.casts.push(cast);
                let skill = self.rules.skill(skill);
                notes.causes.mana |= skill.is_some_and(|skill| skill.has(EffectKind::Mana));
                let far = |skill: &Skill| src == me && !skill.aims_at(self.at, cast.on, 0);
                out.check(!skill.is_some_and(far), Violation::BadHit, || {
                    format!("tick {tick}, {:?}에서 닿지 않는 {cast:?}", self.at)
                });
            }
            ServerMsg::Teleport { id, x, y } if id == me => {
                let from = std::mem::replace(&mut self.at, (x, y));
                notes.leapt = Some(from);
                notes.causes.revived = std::mem::take(&mut self.dead);
                let mut casts = notes.casts.iter();
                let leaps = casts.any(|cast| cast.leaps(me, self.rules));
                // 이동 스킬은 쓴 자리에서 곧게 가고, 지나는 칸을 걸어서 디딘 것으로 친다.
                let mut casts = notes.casts.iter();
                let strides = casts.any(|cast| cast.strides(me, self.at, self.rules));
                let carried = !notes.causes.revived && (leaps || strides);
                if notes.causes.revived {
                    out.check(home_of(from).wakes(self.at), Violation::BadLeap, || {
                        format!("tick {tick}, {from:?}에서 쓰러져 {:?}에서 부활", self.at)
                    });
                }
                if !carried {
                    notes.trod.push(self.at);
                } else if strides {
                    notes.trod.extend(between(from, self.at));
                }
                if !notes.causes.revived && !carried {
                    notes.landed = Some(self.at);
                }
            }
            ServerMsg::Hit { src, dst, .. } => {
                if dst == me {
                    self.take_blow(tick, msg, view, notes, out);
                }
                if src == me && dst != me {
                    self.bitten.insert(dst);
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
            ServerMsg::Death { id } => {
                let mine = self.bitten.remove(&id);
                if let Some((kind, _)) = view.monster(id) {
                    match self.rules.is_boss(kind) {
                        true => notes.felled = true,
                        false if mine => notes.slain.push(kind.id),
                        false => {}
                    }
                }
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
                let away = |at| tick >= at + self.rules.boss.active_ticks;
                let begins = points <= 1 || self.scored.is_none_or(away);
                self.scored = (points > 0 && !notes.joining).then_some(tick);
                if begins || notes.joining {
                    self.began = self.scored.map(|tick| Start {
                        tick,
                        hp_pct: view.boss_hp(),
                        left: notes.boss_left,
                        again: points > 1,
                        reborn: self.boons().total() > 0,
                    });
                }
                notes.points = notes.points.max(points);
            }
            // 보스가 없어지면 점수도 없어진다.
            ServerMsg::Boss { state, .. } if state == boss_state::WAITING => {
                (self.points, self.began, self.scored) = (0, None, None);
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
            ServerMsg::Visited { zones } => notes.visited.push(Visited(zones)),
            _ => {}
        }
    }

    /// 접속하자마자 받은 것으로 시작한다. 그 앞을 모르니 규칙에 맞는지만 본다.
    fn start(&mut self, msgs: &[ServerMsg], out: &mut Findings) {
        let rules = self.rules;
        self.stats = msgs.iter().rev().find_map(OwnStats::heard);
        let level = self.stats.map_or(1, |stats| stats.level);
        // 은혜는 뒤에 오지만 장비와 전념이 맞는지는 은혜를 알아야 안다.
        let boons = msgs.iter().find_map(Boons::heard).unwrap_or_default();
        for msg in msgs {
            match msg {
                ServerMsg::Inventory { items } => self.gear.start(items, boons, level, rules, out),
                ServerMsg::Focus { counts, band } => {
                    let (told, most) = ((counts.as_slice(), *band), boons.kinds_at_once());
                    self.focus.start(told, level, most, rules, out);
                }
                ServerMsg::Blocked { names } => self.blocks.start(names),
                &ServerMsg::Welcome { look, .. } => self.start_look(look, out),
                &ServerMsg::Visited { zones } => {
                    self.visited = Visited(zones);
                    let ok = self.visited.is_sound(self.at);
                    out.check(ok, Violation::BadVisited, || {
                        format!("{:?}에 접속하자마자 {zones:#b}", self.at)
                    });
                }
                _ => {}
            }
        }
        self.hand = self.gear.in_slot(slot::MAIN).map_or(0, |stack| stack.item);
        (self.dress, self.dressed) = (self.worn(), None);
        for msg in msgs {
            self.check_limits(msg, out);
        }
    }

    /// 접속하면 정해진 순서로 온다. 브라우저는 이 일곱으로 화면을 시작한다.
    fn check_greeting(&self, msgs: &[ServerMsg], out: &mut Findings) {
        let ok = match msgs {
            [ServerMsg::Kick { .. }, ..] => true,
            [
                ServerMsg::Welcome { .. },
                ServerMsg::Stats { .. },
                ServerMsg::Inventory { .. },
                ServerMsg::Focus { .. },
                ServerMsg::Boons { .. },
                ServerMsg::Blocked { .. },
                ServerMsg::Visited { .. },
                ..,
            ] => self.stats.is_none(),
            _ => false,
        };
        out.check(ok, Violation::WelcomeOrder, || {
            format!("{:?}", msgs.iter().take(7).collect::<Vec<_>>())
        });
    }
}

#[cfg(test)]
mod tests;
