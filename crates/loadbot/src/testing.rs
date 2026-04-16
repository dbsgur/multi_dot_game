//! 행동 테스트가 함께 쓰는, 봇에게 필요한 만큼만 흉내 낸 서버. 모든 걸음이 바로 받아들여진다.

use std::sync::LazyLock;

use protocol::{ItemStack, PROTOCOL_VERSION, ServerMsg, boss_state, slot};

use crate::behavior::Scene;
use crate::check::{Findings, Own, View};
use crate::map::tests::split_map;
use crate::map::{Map, Pos, step};
use crate::rules::{Boons, Goods, Part, SWAP, exp_need, tests::RULES};

pub const ME: u16 = 1;

static MAP: LazyLock<Map> = LazyLock::new(split_map);

pub struct Fake {
    pub map: &'static Map,
    pub view: View<'static>,
    pub own: Own<'static>,
    pub at: Pos,
    pub tick: u32,
    pub level: u8,
    /// 체력과 마력의 비율.
    pub health: f64,
    pub mana: f64,
    pub gold: u32,
    pub potions: [u8; 2],
    pub items: Vec<ItemStack>,
    pub boons: Boons,
    /// 가 본 안전지대.
    pub visited: u8,
}

impl Fake {
    /// 첫 무기를 든 `level`인 사람.
    pub fn new(weapon: u8, level: u8, at: Pos) -> Self {
        let mut fake = Self {
            map: &MAP,
            view: View::new(&RULES, false),
            own: Own::new(&RULES),
            at,
            tick: 1,
            level,
            health: 1.0,
            mana: 1.0,
            gold: 0,
            potions: [0; 2],
            items: vec![stack(1, first_weapon(weapon), slot::MAIN)],
            boons: Boons::default(),
            visited: 1,
        };
        fake.greet(&[0; 9]);
        fake
    }

    /// 접속한 때로 돌아가 지금의 값을 모두 다시 듣는다.
    pub fn greet(&mut self, focus: &[u8]) {
        (self.view, self.own) = (View::new(&RULES, false), Own::new(&RULES));
        let msgs = [
            welcome(self.at),
            self.stats(),
            ServerMsg::Inventory {
                items: self.items.clone(),
            },
            ServerMsg::Focus {
                counts: focus.to_vec(),
                band: 0,
            },
            self.boons.msg(),
            ServerMsg::Blocked { names: Vec::new() },
            ServerMsg::Visited {
                zones: self.visited,
            },
        ];
        self.frame(&msgs);
    }

    pub fn frame(&mut self, msgs: &[ServerMsg]) {
        self.tick += 1;
        let mut out = Findings::default();
        self.own.frame(self.tick, msgs, &self.view, &mut out);
        self.view.reliable(self.tick, msgs, &mut out);
    }

    fn tell(&mut self, msg: &ServerMsg) {
        self.frame(std::slice::from_ref(msg));
    }

    pub fn stats(&self) -> ServerMsg {
        let ability = RULES.ability(self.level, &self.items, &self.boons).unwrap();
        let share = |max: u32, ratio: f64| (f64::from(max) * ratio) as u32;
        ServerMsg::Stats {
            level: self.level,
            exp: 0,
            exp_need: exp_need(self.level),
            hp: share(ability.max_hp, self.health),
            max_hp: ability.max_hp,
            mp: share(ability.max_mp.into(), self.mana) as u16,
            max_mp: ability.max_mp,
            atk: ability.atk,
            def: ability.def,
            gold: self.gold,
            hp_potion: self.potions[0],
            mp_potion: self.potions[1],
        }
    }

    /// 바뀐 값을 알린다.
    pub fn update(&mut self) {
        let inventory = ServerMsg::Inventory {
            items: self.items.clone(),
        };
        let stats = self.stats();
        self.frame(&[inventory, stats]);
    }

    /// `slot` 칸의 무기를 손에 들어 달라는 요청을 들어준다.
    pub fn turn(&mut self, slot: u8) {
        assert!(RULES.turn(&mut self.items, slot));
        let hand = self.items.iter().find(|s| s.slot == slot::MAIN).unwrap();
        let msgs = [
            ServerMsg::Cooldown {
                skill: SWAP,
                ms: RULES.weapons.swap_cooldown_ms,
            },
            ServerMsg::Weapon {
                id: ME,
                item: hand.item,
                plus: hand.plus,
            },
            ServerMsg::Inventory {
                items: self.items.clone(),
            },
            self.stats(),
        ];
        self.frame(&msgs);
    }

    pub fn hurt(&mut self, health: f64) {
        self.health = health;
        self.update();
    }

    pub fn monster(&mut self, id: u16, kind: u8, (x, y): Pos) {
        self.tell(&ServerMsg::EnterMonster {
            id,
            kind,
            x,
            y,
            dir: 0,
            hp_pct: 100,
        });
    }

    pub fn neighbor(&mut self, id: u16, (x, y): Pos, hp_pct: u8) {
        self.tell(&ServerMsg::EnterPlayer {
            id,
            x,
            y,
            dir: 0,
            level: 1,
            hp_pct,
            weapon: first_weapon(1),
            weapon_plus: 0,
            armor: 0,
            accessory: 0,
            flags: 0,
            rebirths: 0,
            step_ms: 300,
            look: 0,
            name: format!("봇{id}"),
        });
    }

    /// 보스가 나타나 제단에 서 있다.
    pub fn boss(&mut self, id: u16) -> Pos {
        let (x, y) = RULES.boss.altar();
        self.monster(id, RULES.boss.kind.id, (x, y));
        self.tell(&ServerMsg::Boss {
            state: boss_state::ALIVE,
            next_in: 600,
            id,
            x,
            y,
            hp: 10_000,
            max_hp: 10_000,
        });
        (x, y)
    }

    pub fn scene(&self) -> Scene<'_> {
        Scene {
            rules: &RULES,
            map: self.map,
            view: &self.view,
            own: &self.own,
            at: self.at,
            confirmed: self.at,
        }
    }

    /// 봇이 고른 쪽으로 한 칸 간다. 가만히 있으려 하면 `false`.
    pub fn walk(&mut self, dir: Option<u8>) -> bool {
        let Some(dir) = dir else {
            return false;
        };
        self.at = step(self.at, dir).unwrap();
        assert!(self.map.is_walkable(self.at));
        true
    }
}

fn welcome((x, y): Pos) -> ServerMsg {
    ServerMsg::Welcome {
        version: PROTOCOL_VERSION,
        self_id: ME,
        map_hash: 0,
        x,
        y,
        dir: 0,
        guest: true,
        admin: false,
        look: 0,
        name: "나".into(),
    }
}

pub fn stack(uid: u32, item: u8, slot: u8) -> ItemStack {
    ItemStack {
        uid,
        item,
        plus: 0,
        slot,
    }
}

/// `kind`인 무기 가운데 가게에서 가장 먼저 파는 것.
pub fn first_weapon(kind: u8) -> u8 {
    let mut arms = RULES
        .shop
        .entries()
        .iter()
        .filter_map(|entry| match entry.goods {
            Goods::Item { item } => RULES.item(item),
            _ => None,
        });
    let found = arms.find(|item| item.part == Part::Weapon && item.weapon == Some(kind));
    found.unwrap().id
}
