//! 테스트용 세상과 그 안의 클라이언트들.

mod client;

use std::collections::HashMap;

pub use client::{Client, Effects, Life, Seen, dress};
use protocol::{ClientMsg, ItemStack, ServerMsg, slot};

use super::*;
use crate::data::skill::EffectKind;
use crate::focus::Focus;
use crate::map::{TILES, index_of};
use crate::monster::Monster;
use crate::player::CharacterSave;
use crate::status::Lasting;

/// 무기의 종류. 한 칸 앞 하나만 때리는 무기와 멀리서 쏘는 무기다.
pub const KATANA: u8 = 2;
pub const STAFF: u8 = 6;

/// `weapon`의 스킬 열 가운데 아무거나. 필살기와 이동 스킬은 다른 스킬과 번호가 떨어져 있다.
pub fn random_skill(rng: &mut Rng, weapon: u8) -> u8 {
    match rng.below(10) as u8 {
        8 => 72 + weapon,
        9 => 81 + weapon,
        order => (weapon - 1) * 8 + order + 1,
    }
}

/// 필살기의 번호인지. 73번부터 무기마다 하나씩이고, 그 뒤는 이동 스킬이다.
pub fn is_ultimate(skill: u8) -> bool {
    (73..=81).contains(&skill)
}

/// 풀밭만 있는 맵과 WebSocket 클라이언트들.
pub struct Sim {
    pub world: World,
    pub clients: HashMap<u16, Client>,
    tiles: Vec<u8>,
    last: HashMap<u16, Vec<ServerMsg>>,
}

impl Sim {
    /// 몬스터가 없는 맵.
    pub fn new() -> Self {
        Self::with_monsters(&[])
    }

    /// 몬스터마다 (종류의 `id`, x, y). 따로 노는 몬스터들이고, 가만히 두면 돌아다닌다.
    pub fn with_monsters(monsters: &[(u8, i16, i16)]) -> Self {
        Self::with_data(GameData::load(), monsters)
    }

    pub fn with_data(data: &'static GameData, monsters: &[(u8, i16, i16)]) -> Self {
        let kinds = &data.monsters;
        let homes = monsters.iter().zip(0..).map(|(&(id, x, y), slot)| Home {
            kind: kinds.iter().position(|kind| kind.id == id).unwrap(),
            pos: Pos::new(x, y),
            pack: slot..slot + 1,
        });
        Self::with_homes(data, homes.collect())
    }

    pub fn with_homes(data: &'static GameData, homes: Vec<Home>) -> Self {
        let tiles = vec![0; TILES];
        let map = Map::load(&tiles).unwrap();
        let mut world = World::with_monsters(300, map, data, homes.clone(), Rng::new(1));
        // 자기 자리 근처가 아니라 바로 그 칸에서 시작한다.
        for (slot, home) in homes.iter().enumerate() {
            let id = world.ids.take().unwrap();
            let kind = &world.data.monsters[home.kind];
            world.monsters.appear(slot as u16, id, home.pos, kind, 0);
        }
        Self {
            world,
            clients: HashMap::new(),
            tiles,
            last: HashMap::new(),
        }
    }

    /// 몬스터가 맞기만 하고 아무것도 하지 않게 한다.
    pub fn hold_monsters(&mut self) {
        for monster in &mut self.world.monsters.all {
            let forever = Lasting {
                until: u32::MAX,
                ..Lasting::new(EffectKind::Freeze, 0.0, 0, 0, 0, 0)
            };
            monster.statuses.put(forever, monster.id, self.world.tick);
        }
    }

    pub fn monster(&self, slot: usize) -> &Monster {
        &self.world.monsters.all[slot]
    }

    pub fn player(&mut self, id: u16) -> &mut Player {
        let slot = self.world.slot(id).unwrap();
        self.world.player_mut(slot)
    }

    pub fn wall(&mut self, x: i16, y: i16) {
        self.tiles[index_of(Pos::new(x, y))] = 7;
        self.world.map = Map::load(&self.tiles).unwrap();
    }

    pub fn join(&mut self, save: CharacterSave) -> u16 {
        let id = self.world.join(save).unwrap();
        self.clients.insert(id, Client::default());
        id
    }

    pub fn join_at(&mut self, name: &str, x: i16, y: i16) -> u16 {
        self.join_as(name, KATANA, 1, x, y)
    }

    /// `weapon` 종류의 1단계 일반 무기만 든 사람.
    pub fn join_as(&mut self, name: &str, weapon: u8, level: u8, x: i16, y: i16) -> u16 {
        self.join(CharacterSave {
            level,
            pos: Some(Pos::new(x, y)),
            ..CharacterSave::new_guest(name.to_owned(), weapon)
        })
    }

    /// 장비마다 (장비 번호, `protocol::slot`). 번호(uid)는 1부터 차례로 붙는다.
    pub fn join_with(&mut self, name: &str, level: u8, items: &[(u8, u8)], x: i16, y: i16) -> u16 {
        let items = items.iter().zip(1..).map(|(&(item, slot), uid)| ItemStack {
            uid,
            item,
            plus: 0,
            slot,
        });
        self.join(CharacterSave {
            level,
            pos: Some(Pos::new(x, y)),
            items: items.collect(),
            ..CharacterSave::new_guest(name.to_owned(), 1)
        })
    }

    pub fn leave(&mut self, id: u16) -> CharacterSave {
        self.clients.remove(&id);
        self.last.remove(&id);
        self.world.leave(id).unwrap()
    }

    pub fn step(&mut self, id: u16, seq: u16, dir: u8) {
        self.world.handle(id, ClientMsg::Step { seq, dir });
    }

    pub fn say(&mut self, id: u16, text: &str) {
        self.world.handle(
            id,
            ClientMsg::Chat {
                text: text.to_owned(),
            },
        );
    }

    pub fn attack(&mut self, id: u16, target: u16) {
        self.world.handle(id, ClientMsg::Attack { target });
    }

    pub fn skill(&mut self, id: u16, skill: u8, target: u16) {
        self.world.handle(id, ClientMsg::Skill { skill, target });
    }

    /// 재사용 대기와 마력을 채우고 스킬을 쓴 뒤 한 틱 진행한다. 거절되면 실패다.
    pub fn cast(&mut self, id: u16, skill: u8, target: u16) -> Vec<ServerMsg> {
        let player = self.player(id);
        player.cooldowns = Default::default();
        player.mp = player.stats.max_mp;
        self.skill(id, skill, target);
        let msgs = self.tick(id);
        let fx = |msg: &ServerMsg| matches!(msg, ServerMsg::SkillFx { src, .. } if *src == id);
        assert!(msgs.iter().any(fx), "스킬 {skill}이 거절됨: {msgs:?}");
        msgs
    }

    /// 예비 무기를 손에 든다.
    pub fn swap(&mut self, id: u16) {
        self.swap_to(id, slot::SPARE);
    }

    /// 무기 칸 `slot`의 무기를 손에 든다.
    pub fn swap_to(&mut self, id: u16, slot: u8) {
        self.world.handle(id, ClientMsg::Swap { slot });
    }

    pub fn look(&mut self, id: u16, look: u32) {
        self.world.handle(id, ClientMsg::Look { look });
    }

    pub fn rebirth(&mut self, id: u16, boon: u8, weapon: u8) {
        self.world.handle(id, ClientMsg::Rebirth { boon, weapon });
    }

    pub fn block(&mut self, id: u16, name: &str, on: bool) {
        let name = name.to_owned();
        self.world.handle(id, ClientMsg::Block { name, on });
    }

    /// `msg`를 보내고 한 틱 진행해 `id`가 받은 메시지를 돌려준다.
    pub fn ask(&mut self, id: u16, msg: ClientMsg) -> Vec<ServerMsg> {
        self.world.handle(id, msg);
        self.tick(id)
    }

    pub fn advance(&mut self) {
        self.clear();
        self.world.tick(|id, output| {
            if let Some(frame) = output.single_frame() {
                let msgs = self.clients.get_mut(&id).unwrap().receive_frame(&frame);
                self.last.insert(id, msgs);
            }
        });
    }

    pub fn advance_by(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.advance();
        }
    }

    /// 한 틱 진행하고 `id`가 받은 메시지를 돌려준다.
    pub fn tick(&mut self, id: u16) -> Vec<ServerMsg> {
        self.advance();
        self.last(id).to_vec()
    }

    /// 마지막 틱에 받은 메시지.
    pub fn last(&self, id: u16) -> &[ServerMsg] {
        self.last.get(&id).map_or(&[], Vec::as_slice)
    }

    /// 마지막 틱에 받은 이동 (id, x, y, dir).
    pub fn moves(&self, id: u16) -> Vec<(u16, i16, i16, u8)> {
        self.last(id)
            .iter()
            .flat_map(|msg| match msg {
                ServerMsg::Moves { moves } => moves.as_slice(),
                _ => &[],
            })
            .map(|m| (m.id, m.x, m.y, m.dir))
            .collect()
    }

    pub fn clear(&mut self) {
        self.last.clear();
    }

    /// `viewer`의 화면에 보이는 플레이어와 몬스터들.
    pub fn sees(&self, viewer: u16) -> Vec<u16> {
        let mut ids: Vec<u16> = self.clients[&viewer].others.keys().copied().collect();
        ids.sort_unstable();
        ids
    }
}

/// 장비에 대해 언제나 맞아야 하는 것.
pub fn check_gear(player: &Player) {
    let items = player.bag.items();
    for (i, stack) in items.iter().enumerate() {
        let item = GameData::load().item(stack.item).unwrap();
        let fits = item.fits(stack.slot) && player.boons.opens(stack.slot);
        let strong = player.boons.lets_wear(player.level, item.level);
        assert!(stack.slot == slot::BAG || (fits && strong));
        assert!(stack.uid < player.bag.next_uid());
        for other in &items[..i] {
            assert_ne!(other.uid, stack.uid, "번호가 겹침");
            assert!(
                stack.slot == slot::BAG || stack.slot != other.slot,
                "한 칸에 둘"
            );
        }
    }
    assert_eq!(
        player.stats,
        crate::stats::Stats::of(player.level, &player.bag, &player.boons)
    );
}

/// 메시지에 담긴 거절 이유들.
pub fn refusals(msgs: &[ServerMsg]) -> Vec<u8> {
    msgs.iter()
        .filter_map(|msg| match msg {
            ServerMsg::Reject { code } => Some(*code),
            _ => None,
        })
        .collect()
}

/// 메시지에 담긴 `Hit`마다 (src, dst, 양, 종류, 남은 체력 %).
pub fn hits(msgs: &[ServerMsg]) -> Vec<(u16, u16, u32, u8, u8)> {
    msgs.iter()
        .filter_map(|msg| match *msg {
            ServerMsg::Hit {
                src,
                dst,
                amount,
                kind,
                hp_pct,
            } => Some((src, dst, amount, kind, hp_pct)),
            _ => None,
        })
        .collect()
}

/// 메시지에 담긴 `Status`마다 (대상, 종류, 백분율, ms, 건 사람).
pub fn effects(msgs: &[ServerMsg]) -> Vec<(u16, u8, u8, u16, u16)> {
    msgs.iter()
        .filter_map(|msg| match *msg {
            ServerMsg::Status {
                id,
                status,
                value,
                ms,
                src,
            } => Some((id, status, value, ms, src)),
            _ => None,
        })
        .collect()
}

/// 30레벨이고 모든 무기의 전념이 `focus`만큼 쌓인 사람. `weapon` 종류의 1단계 일반 무기만 들었다.
pub fn veteran(name: &str, weapon: u8, focus: u8, x: i16, y: i16) -> CharacterSave {
    CharacterSave {
        level: 30,
        pos: Some(Pos::new(x, y)),
        focus: Focus {
            counts: [focus; 9],
            band: 0,
        },
        ..CharacterSave::new_guest(name.to_owned(), weapon)
    }
}
