//! 혼자이거나 함께 사냥하는 봇들.

use protocol::ServerMsg;
use world::{CharacterSave, Config, Map, Pos, World, Zone, zone_at};

use crate::bot::{Bot, Friend};
use crate::common::rules::{Kind, Rules};
use crate::land::{Land, depth};
use crate::skills::{BEADS, ORB};

/// 이만큼 안에 있으면 함께 있는 것으로 본다.
const TOGETHER: u8 = 8;

/// 여러 판이 함께 쓰는 것.
pub struct Stage {
    pub rules: Rules,
    pub land: Land,
    tiles: Vec<u8>,
}

impl Stage {
    pub fn new(tiles: Vec<u8>) -> Self {
        let land = Land::new(&Map::load(&tiles).expect("valid map"));
        Self {
            rules: Rules::load(),
            land,
            tiles,
        }
    }
}

pub struct Party<'a> {
    pub world: World,
    pub bots: Vec<Bot<'a>>,
    pub now: u32,
    /// 마을에 갈 일이 있어 새 싸움을 걸지 않는다.
    pub going_home: bool,
    resting: bool,
}

impl<'a> Party<'a> {
    pub fn new(
        stage: &'a Stage,
        saves: Vec<CharacterSave>,
        seed: u64,
        boss_after: Option<u32>,
    ) -> Self {
        let config = Config {
            max_players: saves.len() as u16,
            seed,
            boss_first_ticks: boss_after,
        };
        let map = Map::load(&stage.tiles).expect("valid map");
        let mut world = World::new(config, map);
        let bots = (seed..).map(|n| n.wrapping_mul(0x9e37_79b9));
        let bots = bots.zip(saves).map(|(seed, save)| {
            let weapon = stage.rules.item(save.items[0].item).weapon;
            let id = world.join(save).expect("not full");
            Bot::new(
                &stage.rules,
                &stage.land,
                weapon.expect("holds a weapon"),
                id,
                seed,
            )
        });
        let bots = bots.collect();
        let mut party = Self {
            world,
            bots,
            now: 0,
            going_home: false,
            resting: false,
        };
        party.tick(|_, _, _| {});
        party
    }

    /// 봇들이 정한 것을 보내고 한 틱을 보낸다.
    pub fn tick(&mut self, mut hear: impl FnMut(usize, &Bot, &ServerMsg)) {
        for bot in &mut self.bots {
            for msg in bot.out.drain(..) {
                self.world.handle(bot.me.id, msg);
            }
        }
        let mut frames = Vec::new();
        self.world
            .tick(|id, output| frames.push((id, output.single_frame())));
        self.now += 1;
        for (id, frame) in frames {
            let i = self.bots.iter().position(|bot| bot.me.id == id);
            let i = i.expect("one of us");
            for msg in self.bots[i].read(frame, self.now) {
                hear(i, &self.bots[i], &msg);
            }
        }
    }

    pub fn friends(&self) -> Vec<Friend> {
        self.bots.iter().map(Bot::as_friend).collect()
    }

    /// 레벨이 오른 사람을 `level`로 되돌린다. 나갔다 들어온 것과 같다.
    pub fn keep_level(&mut self, level: u8) {
        for bot in &mut self.bots {
            if bot.me.stats.level > level && !bot.me.dead {
                let save = self.world.leave(bot.me.id).expect("is playing");
                let save = CharacterSave {
                    level,
                    exp: 0,
                    ..save
                };
                bot.come_back(self.world.join(save).expect("not full"));
            }
        }
    }

    /// `kind`를 찾아다니며 함께 사냥한다. 맨 앞 사람이 이끈다.
    /// 체력이 `enough`보다 적으면 쉬고 나서 덤빈다.
    pub fn hunt(&mut self, kind: &Kind, enough: f64) {
        let mut living = (0..self.bots.len()).filter(|&i| !self.bots[i].me.dead);
        let first = living.next();
        // 되살아난 사람은 남아서 싸우던 사람을 찾아간다.
        let mut all = first.into_iter().chain(living);
        let outside = all.find(|&i| !self.bots[i].in_town());
        let Some(leader) = outside.or(first) else {
            return;
        };
        let friends = self.friends();
        self.take_breath(leader, enough);
        self.bots[leader].target = self.leader_target(leader, kind);
        let (lead, goal) = (self.bots[leader].me.at, self.bots[leader].target);
        for i in 0..self.bots.len() {
            if i != leader {
                self.bots[i].target = self.follower_target(i, leader);
            }
            let bot = &mut self.bots[i];
            if bot.me.dead {
                continue;
            }
            if let Some(target) = bot.target {
                bot.engage(target, &friends, (i != leader).then_some(lead));
                continue;
            }
            // 싸우지 않는 동안에는 치유하고 쉰다.
            bot.cast(None, &friends);
            if self.resting {
                bot.drink(0.6, 0.5);
            }
            if i != leader {
                bot.follow(lead, 1);
            } else if self.going_home {
                bot.go_to_town();
            } else if self.resting {
                bot.keep_away();
            } else if goal.is_none() && friends.iter().all(|f| f.at.distance(lead) <= TOGETHER) {
                bot.roam(kind);
            }
        }
    }

    /// 한 사람이라도 지쳤으면 다 같이 쉰다. 싸우는 중에는 쉬지 못한다.
    fn take_breath(&mut self, leader: usize, enough: f64) {
        let living = || self.bots.iter().filter(|bot| !bot.me.dead);
        let tired = |bot: &Bot, hp: f64, mp: f64| bot.hp_ratio() < hp || bot.mp_ratio() < mp;
        let busy = self.attacker(leader, &self.bots[leader]).is_some();
        self.resting = match self.resting {
            _ if self.going_home || busy => false,
            true => living().any(|bot| tired(bot, 0.95, 0.4)),
            false => living().any(|bot| tired(bot, enough, 0.15)),
        };
    }

    /// 싸우던 상대를 끝까지 잡고, 없으면 붙은 상대부터, 그것도 없으면 새 사냥감을 고른다.
    fn leader_target(&self, leader: usize, kind: &Kind) -> Option<u16> {
        let bot = &self.bots[leader];
        if let Some(target) = bot
            .current(bot.me.at)
            .or_else(|| self.attacker(leader, bot))
        {
            return Some(target);
        }
        let living = self.bots.iter().filter(|bot| !bot.me.dead);
        let gathered = { living }.all(|own| own.me.at.distance(bot.me.at) <= TOGETHER);
        if self.resting || self.going_home || !gathered || bot.in_town() {
            return None;
        }
        self.fresh(leader, kind)
    }

    /// 이끄는 사람의 상대를 함께 때린다. 나눠 맡으면 1.6배를 받지 못해 손해다.
    fn follower_target(&self, i: usize, leader: usize) -> Option<u16> {
        let (bot, lead) = (&self.bots[i], &self.bots[leader]);
        if bot.me.dead || bot.in_town() {
            return None;
        }
        let shared = lead.target.filter(|id| bot.me.monsters.contains_key(id));
        shared.or_else(|| self.attacker(i, bot))
    }

    /// 우리에게 붙어 있는, 아직 아무도 맡지 않은 몬스터.
    fn attacker(&self, i: usize, bot: &Bot) -> Option<u16> {
        let near = bot.me.nearest(|id, m| {
            let close = self.bots.iter().any(|b| m.at.distance(b.me.at) <= 1);
            let angry = bot.is_aggressive(m.kind) || m.hp_pct < 100;
            angry && close && self.is_free(i, id)
        });
        near.map(|(id, _)| id)
    }

    /// 가장 가까운, 다치지 않은 사냥감.
    fn fresh(&self, leader: usize, kind: &Kind) -> Option<u16> {
        let bot = &self.bots[leader];
        let found = bot.me.nearest(|id, m| {
            let own = bot.rules.kind(m.kind);
            bot.is_worth(own, kind) && m.hp_pct == 100 && self.is_free(leader, id)
        });
        found.map(|(id, _)| id)
    }

    /// 다른 사람이 맡은 상대가 아닌지. 내가 노리던 것을 함께 때리는 것은 괜찮다.
    fn is_free(&self, i: usize, id: u16) -> bool {
        let mine = self.bots[i].target == Some(id);
        let taken = self.bots.iter().any(|bot| bot.target == Some(id));
        !self.bots[i].is_avoided(id) && (mine || !taken)
    }
}

impl Bot<'_> {
    /// `target`과 싸운다. `lead`가 있으면 그 사람 곁에 머문다.
    pub fn engage(&mut self, target: u16, friends: &[Friend], lead: Option<Pos>) {
        self.attack(target, friends);
        let at = self.me.monsters[&target].at;
        let distance = at.distance(self.me.at);
        // 돕는 사람은 이끄는 사람에게 버프가 닿아야 한다.
        if let Some(lead) = lead.filter(|_| matches!(self.weapon.id, ORB | BEADS))
            && lead.distance(self.me.at) > 3
        {
            self.follow(lead, 2);
        } else if distance > self.weapon.range || self.in_town() {
            self.approach(at, self.weapon.range);
        } else if self.weapon.range > 2 {
            let all = self.me.nearest(|_, m| m.hp_pct < 100 || m.at == at);
            if let Some((near, 0..=3)) = all {
                self.back_off(self.me.monsters[&near].at);
            }
        }
    }

    /// 싸우던 상대. `center`에서 너무 멀어졌으면 놓아준다.
    fn current(&self, center: Pos) -> Option<u16> {
        self.target.filter(|id| {
            let monster = self.me.monsters.get(id);
            monster.is_some_and(|m| m.at.distance(center) <= 9) && !self.is_avoided(*id)
        })
    }

    fn follow(&mut self, lead: Pos, within: u8) {
        if self.can_step() && self.me.at.distance(lead) > within {
            self.path = self
                .land
                .path(self.me.at, |pos| pos.distance(lead) <= within);
            self.walk();
        }
    }

    /// 먼저 공격하는 몬스터에게서 떨어져 쉰다.
    pub fn keep_away(&mut self) {
        let danger = self.me.nearest(|_, m| self.is_aggressive(m.kind));
        let Some((id, 0..=10)) = danger else {
            return;
        };
        if self.path.is_empty() && self.can_step() {
            let threat = self.me.monsters[&id].at;
            let here = depth(self.me.at);
            let safe = |pos: Pos| pos.distance(threat) > 12 && depth(pos) <= here;
            self.path = self.land.path(self.me.at, safe);
            self.path.truncate(4);
        }
        self.walk();
    }

    fn go_to_town(&mut self) {
        if self.can_step() {
            // 가까운 문 밖의 안전지대로 가면, 가는 길의 몬스터 때문에 첫 삶을 견줄 수 없다.
            let is_town = |pos| zone_at(pos) == Zone::HOME;
            self.path = self.land.path(self.me.at, is_town);
            self.walk();
        }
    }
}
