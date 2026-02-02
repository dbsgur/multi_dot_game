//! 봇의 손. 때리고, 스킬과 물약을 쓰고, 걷는다. 무엇을 할지는 `hunt`, `town`, `raid`가 정한다.

use std::collections::VecDeque;

use protocol::{ClientMsg, ServerMsg, reject, slot};
use world::{MAP_SIZE, Pos, TICKS_PER_SEC, Zone, zone_at};

use crate::common::Screen;
use crate::common::rules::{Kind, Rules, Weapon};
use crate::land::{Land, depth};

/// 걷는 데 걸리는 틱 수.
const STEP_TICKS: u32 = 3;
/// 스킬을 쓰고 쉬는 틱 수.
const REST_TICKS: u32 = 7;
const HP: usize = 0;
const MP: usize = 1;

/// 함께 다니는 사람끼리 아는 것.
#[derive(Clone)]
pub struct Friend {
    pub at: Pos,
    pub hp: f64,
    pub max_hp: f64,
    pub mp: f64,
    pub max_mp: f64,
    pub atk: f64,
    pub def: f64,
    /// 기본 공격 사이의 초.
    pub every: f64,
    /// 초당 잃고 있는 체력.
    pub pain: f64,
}

pub struct Bot<'a> {
    pub rules: &'a Rules,
    pub land: &'a Land,
    pub weapon: &'a Weapon,
    pub me: Screen,
    pub now: u32,
    /// 이번 틱에 보낼 요청들.
    pub out: Vec<ClientMsg>,
    /// 지금 가고 있는 길. 다음에 갈 방향이 맨 앞에 있다.
    pub path: VecDeque<u8>,
    pub drunk: [u32; 2],
    /// 지금 싸우는 몬스터.
    pub target: Option<u16>,
    /// 나를 때린 마지막 몬스터의 레벨.
    pub hurt_by: u8,
    /// 초당 잃고 있는 체력. 최근 몇 초의 평균이다.
    pub pain: f64,
    /// 마지막으로 때리거나 맞은 때.
    pub fought_at: u32,
    /// 다쳐서 물러나 있는지.
    pub hiding: bool,
    /// 누르기만 하고 스킬은 쓰지 않는다.
    pub only_attacks: bool,
    seq: u16,
    step_at: u32,
    rest_until: u32,
    /// 스킬마다, 다시 쓸 수 있는 때. `order` 순서.
    ready_at: [u32; 8],
    drink_at: [u32; 2],
    /// 때릴 수 없다고 거절당한 몬스터와, 다시 노려도 되는 때.
    avoid: Option<(u16, u32)>,
    rolls: u64,
}

impl<'a> Bot<'a> {
    pub fn new(rules: &'a Rules, land: &'a Land, weapon: u8, id: u16, seed: u64) -> Self {
        Self {
            rules,
            land,
            weapon: rules.weapon(weapon),
            me: Screen::new(id),
            now: 0,
            out: Vec::new(),
            path: VecDeque::new(),
            drunk: [0; 2],
            target: None,
            hurt_by: 0,
            pain: 0.0,
            fought_at: 0,
            hiding: false,
            only_attacks: false,
            seq: 0,
            step_at: 0,
            rest_until: 0,
            ready_at: [0; 8],
            drink_at: [0; 2],
            avoid: None,
            rolls: seed,
        }
    }

    pub fn read(&mut self, frame: Option<Vec<u8>>, now: u32) -> Vec<ServerMsg> {
        self.now = now;
        self.pain *= 0.98;
        let msgs = frame.map(|frame| self.me.read(&frame)).unwrap_or_default();
        for msg in &msgs {
            match *msg {
                ServerMsg::Cooldown { skill, ms } => {
                    let own = self.rules.skills.iter().find(|own| own.id == skill);
                    if let Some(skill) = own {
                        self.ready_at[usize::from(skill.order)] = now + ms / 100;
                    }
                }
                ServerMsg::StepAck { ok: false, .. } | ServerMsg::Teleport { .. } => {
                    self.path.clear();
                }
                ServerMsg::Reject {
                    code: reject::NOT_FOUND,
                } => self.avoid = self.target.map(|id| (id, now + 50)),
                ServerMsg::Hit {
                    src, dst, amount, ..
                } if dst == self.me.id && src != dst => {
                    if let Some(monster) = self.me.monsters.get(&src) {
                        self.hurt_by = self.rules.kind(monster.kind).level;
                        self.fought_at = now;
                        self.pain += f64::from(amount) * 0.02 * f64::from(TICKS_PER_SEC);
                    }
                }
                _ => {}
            }
        }
        msgs
    }

    /// 같은 캐릭터로 다시 들어왔다.
    pub fn come_back(&mut self, id: u16) {
        // 첫 프레임이 올 때까지는 나가기 전에 알던 것으로 움직인다.
        self.me = Screen {
            at: self.me.at,
            stats: self.me.stats,
            ..Screen::new(id)
        };
        self.path.clear();
        self.target = None;
    }

    pub fn as_friend(&self) -> Friend {
        let stats = self.me.stats;
        Friend {
            at: self.me.at,
            hp: stats.hp.into(),
            max_hp: stats.max_hp.into(),
            mp: stats.mp.into(),
            max_mp: stats.max_mp.into(),
            atk: stats.atk.into(),
            def: stats.def.into(),
            every: f64::from(self.weapon.attack_ticks) / f64::from(TICKS_PER_SEC),
            pain: self.pain,
        }
    }

    pub fn focus(&self) -> u8 {
        self.me.focus[usize::from(self.weapon.id) - 1]
    }

    pub fn hp_ratio(&self) -> f64 {
        f64::from(self.me.stats.hp) / f64::from(self.me.stats.max_hp.max(1))
    }

    pub fn mp_ratio(&self) -> f64 {
        f64::from(self.me.stats.mp) / f64::from(self.me.stats.max_mp.max(1))
    }

    /// 손에 든 무기의 공격력. 강화한 것까지 어림한다.
    pub fn weapon_atk(&self) -> f64 {
        let hand = self.me.items.iter().find(|own| own.slot == slot::MAIN);
        hand.map_or(0.0, |own| {
            let atk = f64::from(self.rules.item(own.item).atk);
            atk + (atk * 0.08).max(1.0) * f64::from(own.plus)
        })
    }

    pub fn is_aggressive(&self, kind: u8) -> bool {
        self.rules.kind(kind).aggro_range > 0
    }

    pub fn is_avoided(&self, id: u16) -> bool {
        let avoided = |(avoided, until)| avoided == id && self.now < until;
        self.avoid.is_some_and(avoided)
    }

    pub fn in_town(&self) -> bool {
        zone_at(self.me.at) == Zone::Town
    }

    /// 사거리 안이면 때리고 스킬을 쓴다. `friends`에는 나도 들어 있다.
    pub fn attack(&mut self, target: u16, friends: &[Friend]) {
        self.drink(0.5, 0.35);
        self.cast(Some(target), friends);
        let at = self.me.monsters[&target].at;
        if at.distance(self.me.at) <= self.weapon.range && !self.in_town() {
            self.fought_at = self.now;
            // 너무 이른 요청은 서버가 버리므로 누르고 있는 것과 같다.
            self.out.push(ClientMsg::Attack { target });
        }
    }

    /// 지금 가장 쓸모 있는 스킬을 쓴다.
    pub fn cast(&mut self, target: Option<u16>, friends: &[Friend]) {
        if self.only_attacks || self.now < self.rest_until {
            return;
        }
        let (level, mp) = (self.me.stats.level, self.me.stats.mp);
        let ready = self
            .rules
            .open_skills(self.weapon.id, level, self.focus())
            .filter(|s| self.now >= self.ready_at[usize::from(s.order)] && s.mp <= mp);
        let best = ready
            .map(|skill| (skill, self.gain(skill, target, friends)))
            .filter(|&(_, gain)| gain > 0.0)
            .max_by(|(_, a), (_, b)| a.total_cmp(b));
        if let Some((skill, _)) = best {
            self.ready_at[usize::from(skill.order)] = self.now + TICKS_PER_SEC;
            self.rest_until = self.now + REST_TICKS;
            self.fought_at = self.now;
            self.out.push(ClientMsg::Skill {
                skill: skill.id,
                target: target.unwrap_or(0),
            });
        }
    }

    /// 체력이나 마력이 이 비율보다 낮으면 물약을 마신다.
    pub fn drink(&mut self, hp: f64, mp: f64) {
        for (kind, low) in [
            (HP, self.hp_ratio() < hp),
            (MP, !self.only_attacks && self.mp_ratio() < mp),
        ] {
            if low && self.me.stats.potions[kind] > 0 && self.now >= self.drink_at[kind] {
                self.drink_at[kind] = self.now + 8 * TICKS_PER_SEC;
                self.drunk[kind] += 1;
                self.out.push(ClientMsg::UsePotion { kind: kind as u8 });
            }
        }
    }

    pub fn can_step(&self) -> bool {
        self.now >= self.step_at
    }

    /// 대상에게 `reach`칸까지 다가간다.
    pub fn approach(&mut self, at: Pos, reach: u8) {
        if self.can_step() {
            let land = self.land;
            let near = |pos: Pos| pos.distance(at) <= reach && zone_at(pos) != Zone::Town;
            self.path = land.path(self.me.at, near);
            self.walk();
        }
    }

    /// 쏘면서 물러난다. 사람은 언제나 딱 맞게 물러나지 못하므로 가끔 놓친다.
    pub fn back_off(&mut self, from: Pos) {
        if !self.can_step() || self.roll(3) == 0 {
            return;
        }
        let others = self.me.monsters.values();
        let strangers: Vec<Pos> = others
            .filter(|m| m.at != from && m.hp_pct == 100 && self.is_aggressive(m.kind))
            .map(|m| m.at)
            .collect();
        let here = self.me.at;
        let ways = (0..4).filter_map(|dir| self.land.step(here, dir).map(|to| (dir, to)));
        let safe = |to: Pos| strangers.iter().all(|&at| at.distance(to) > 7);
        // 거리는 긴 쪽만 보므로, 같으면 옆으로 벗어나는 쪽이 낫다.
        let apart = |to: Pos| {
            let off = u32::from(to.x.abs_diff(from.x)) + u32::from(to.y.abs_diff(from.y));
            u32::from(to.distance(from)) * 100 + off
        };
        let best = ways
            .filter(|&(_, to)| to.distance(from) >= here.distance(from))
            .filter(|&(_, to)| safe(to) && zone_at(to) != Zone::Town)
            .max_by_key(|&(_, to)| apart(to));
        if let Some((dir, _)) = best {
            self.path = VecDeque::from([dir]);
            self.walk();
        }
    }

    pub fn walk(&mut self) {
        if !self.can_step() {
            return;
        }
        let Some(dir) = self.path.pop_front() else {
            return;
        };
        self.seq = self.seq.wrapping_add(1);
        self.step_at = self.now + STEP_TICKS;
        let seq = self.seq;
        self.out.push(ClientMsg::Step { seq, dir });
    }

    /// `kind`가 사는 구역의 아무 데나 찾아간다.
    pub fn roam(&mut self, kind: &Kind) {
        if !self.can_step() {
            return;
        }
        if self.path.is_empty() {
            let rules = self.rules;
            let peers = rules.monsters.iter().filter(|peer| peer.zone == kind.zone);
            let peers: Vec<u8> = peers.map(|peer| peer.id).collect();
            let rank = peers.iter().position(|&id| id == kind.id).unwrap();
            let (inner, outer) = [(24, 55), (55, 92), (92, 127)][usize::from(kind.zone) - 1];
            let width = (outer - inner) / peers.len();
            let ring = inner + rank * width + 1..=inner + (rank + 1) * width;
            let goal = loop {
                let pos = Pos::new(self.roll(MAP_SIZE) as u8, self.roll(MAP_SIZE) as u8);
                if ring.contains(&depth(pos)) && pos.distance(self.me.at) < 60 {
                    break pos;
                }
                // 너무 멀면 가까운 쪽으로 조금씩.
                if !ring.contains(&depth(self.me.at)) && self.roll(200) == 0 {
                    break pos;
                }
            };
            let land = self.land;
            self.path = land.path(self.me.at, |pos| pos.distance(goal) <= 1);
        }
        self.walk();
    }

    pub fn roll(&mut self, n: usize) -> usize {
        self.rolls = self
            .rolls
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.rolls >> 33) as usize % n
    }
}
