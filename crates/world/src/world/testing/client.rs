//! 서버가 보낸 바이트만 보고 화면 상태를 만드는 클라이언트.

use std::collections::{BTreeMap, HashMap, HashSet};

use protocol::{ItemStack, ServerMsg, decode_frame, player_flag, slot};

use crate::boss::tests::IMUGI;
use crate::map::Pos;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub pos: Pos,
    pub dir: u8,
    pub hp_pct: u8,
    /// 쓰러져 있는 플레이어.
    pub dead: bool,
    /// 플레이어면 `None`.
    pub monster: Option<u8>,
    /// 손에 든 무기의 장비 번호와 강화 수치. 몬스터면 0.
    pub weapon: (u8, u16),
    pub life: Life,
    pub statuses: Effects,
    /// 마지막으로 위치를 적용한 틱.
    tick: u32,
}

/// 사람의 이름표와 걸음, 겉모습에 보이는 것. 몬스터면 모두 0이다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Life {
    pub level: u8,
    pub rebirths: u16,
    pub step_ms: u16,
    pub look: u32,
    /// 낀 갑옷과 장신구의 장비 번호.
    pub gear: (u8, u8),
}

/// 걸린 효과마다 (백분율, 끝나는 틱). 열쇠는 `protocol::status`이고, 다 된 것도 남아 있다.
pub type Effects = BTreeMap<u8, (u8, u32)>;

#[derive(Default)]
pub struct Client {
    id: u16,
    pub pos: Option<Pos>,
    pub dead: bool,
    /// 내 겉모습.
    pub look: u32,
    /// 남들에게 보이는, 내가 낀 갑옷과 장신구. 처음에는 가방으로 안다.
    pub gear: Option<(u8, u8)>,
    /// 마지막으로 받은 `Stats`.
    pub stats: Option<ServerMsg>,
    /// `Cooldown.skill`마다 다시 쓸 수 있는 틱. 지난 것도 남아 있다.
    pub cooldowns: BTreeMap<u8, u32>,
    pub items: Vec<ItemStack>,
    /// (무기마다 쌓인 전념, 이번 구간)
    pub focus: (Vec<u8>, u16),
    /// 마지막으로 받은 `Boons`.
    pub boons: Option<ServerMsg>,
    pub blocked: Vec<String>,
    pub statuses: Effects,
    pub others: HashMap<u16, Seen>,
    last_stream_tick: u32,
}

/// `items` 가운데 낀 갑옷과 장신구의 장비 번호. 없으면 0.
pub fn dress(items: &[ItemStack]) -> (u8, u8) {
    let worn = |slot: u8| {
        let mut worn = items.iter().filter(|stack| stack.slot == slot);
        worn.next().map_or(0, |stack| stack.item)
    };
    (worn(slot::ARMOR), worn(slot::ACCESSORY))
}

impl Client {
    /// 순서대로 도착하는 통로(WebSocket, 스트림).
    pub fn receive_frame(&mut self, frame: &[u8]) -> Vec<ServerMsg> {
        let (tick, msgs) = decode_frame(frame).unwrap();
        assert!(tick > self.last_stream_tick, "틱은 항상 커져야 한다");
        self.last_stream_tick = tick;
        check_order(&msgs);
        for msg in &msgs {
            self.receive(tick, msg);
        }
        msgs
    }

    fn receive(&mut self, tick: u32, msg: &ServerMsg) {
        match *msg {
            ServerMsg::Welcome {
                self_id,
                x,
                y,
                look,
                ..
            } => {
                self.id = self_id;
                self.pos = Some(Pos::new(x, y));
                self.look = look;
            }
            ServerMsg::StepAck { x, y, .. } => self.pos = Some(Pos::new(x, y)),
            ServerMsg::Stats { .. } => self.stats = Some(msg.clone()),
            ServerMsg::Cooldown { skill, ms } => {
                assert!(ms % 100 == 0, "틱으로 떨어지지 않는 {ms}ms");
                self.cooldowns.insert(skill, tick + ms / 100);
            }
            ServerMsg::Inventory { ref items } => {
                self.items.clone_from(items);
                self.gear.get_or_insert_with(|| dress(items));
            }
            ServerMsg::Focus { ref counts, band } => self.focus = (counts.clone(), band),
            ServerMsg::Boons { .. } => self.boons = Some(msg.clone()),
            ServerMsg::Reborn {
                id,
                rebirths,
                step_ms,
            } => {
                if let Some(seen) = self.others.get_mut(&id) {
                    assert_eq!(seen.life.level, 30, "30레벨이 아닌데 환생함");
                    assert!(!seen.dead, "쓰러진 사람이 환생함");
                    seen.life = Life {
                        level: 1,
                        rebirths,
                        step_ms,
                        ..seen.life
                    };
                } else {
                    assert_eq!(id, self.id, "모르는 번호의 환생");
                }
            }
            ServerMsg::LevelUp { id, level } => {
                if let Some(seen) = self.others.get_mut(&id) {
                    assert!(level > seen.life.level);
                    seen.life.level = level;
                } else {
                    assert_eq!(id, self.id, "모르는 번호의 레벨");
                }
            }
            ServerMsg::Blocked { ref names } => self.blocked.clone_from(names),
            ServerMsg::Weapon { id, item, plus } => {
                if let Some(seen) = self.others.get_mut(&id) {
                    assert_ne!(seen.weapon, (item, plus), "바뀌지 않았는데 알림");
                    seen.weapon = (item, plus);
                } else {
                    assert_eq!(id, self.id, "모르는 번호의 무기");
                }
            }
            ServerMsg::Look { id, look } => {
                let shown = match self.others.get_mut(&id) {
                    Some(seen) => &mut seen.life.look,
                    None => {
                        assert_eq!(id, self.id, "모르는 번호의 겉모습");
                        &mut self.look
                    }
                };
                assert_ne!(*shown, look, "바뀌지 않았는데 알림");
                *shown = look;
            }
            ServerMsg::Gear {
                id,
                armor,
                accessory,
            } => {
                let shown = match self.others.get_mut(&id) {
                    Some(seen) => &mut seen.life.gear,
                    None => {
                        assert_eq!(id, self.id, "모르는 번호의 장비");
                        self.gear.as_mut().expect("가방보다 먼저 온 장비 소식")
                    }
                };
                assert_ne!(*shown, (armor, accessory), "바뀌지 않았는데 알림");
                *shown = (armor, accessory);
            }
            ServerMsg::EnterPlayer {
                id,
                x,
                y,
                dir,
                level,
                hp_pct,
                weapon,
                weapon_plus,
                armor,
                accessory,
                flags,
                rebirths,
                step_ms,
                look,
                ..
            } => {
                let dead = flags & player_flag::DEAD != 0;
                assert_eq!(dead, hp_pct == 0);
                let life = Life {
                    level,
                    rebirths,
                    step_ms,
                    look,
                    gear: (armor, accessory),
                };
                let weapon = (weapon, weapon_plus);
                self.enter(id, tick, Pos::new(x, y), dir, hp_pct, Err((weapon, life)));
            }
            ServerMsg::EnterMonster {
                id,
                kind,
                x,
                y,
                dir,
                hp_pct,
            } => {
                assert!(hp_pct > 0);
                self.enter(id, tick, Pos::new(x, y), dir, hp_pct, Ok(kind));
            }
            ServerMsg::Leave { ref ids } => {
                for id in ids {
                    assert!(self.others.remove(id).is_some(), "모르는 {id} 나감");
                }
            }
            ServerMsg::Moves { ref moves } => {
                let ids: HashSet<u16> = moves.iter().map(|m| m.id).collect();
                assert_eq!(ids.len(), moves.len(), "한 틱에 한 번만 움직인다");
                for m in moves {
                    assert!(self.others.contains_key(&m.id), "안 보이는 {} 이동", m.id);
                    self.apply(tick, m);
                }
            }
            ServerMsg::Hit {
                src, dst, hp_pct, ..
            } => {
                let known = |id| id == self.id || self.others.contains_key(&id);
                assert!(known(src) || known(dst), "나와 상관없는 {msg:?}");
                if let Some(seen) = self.others.get(&dst)
                    && seen.monster == Some(IMUGI)
                {
                    assert!(known(src) || hp_pct == 0, "모르는 사람이 보스를 때림");
                }
                if let Some(seen) = self.others.get_mut(&dst) {
                    assert!(!seen.dead, "쓰러진 사람이 맞음");
                    seen.hp_pct = hp_pct;
                }
            }
            ServerMsg::Status {
                id,
                status,
                value,
                ms,
                ..
            } => {
                let statuses = match self.others.get_mut(&id) {
                    Some(seen) => &mut seen.statuses,
                    None => {
                        assert_eq!(id, self.id, "모르는 번호의 효과");
                        &mut self.statuses
                    }
                };
                if ms > 0 {
                    statuses.insert(status, (value, tick + u32::from(ms) / 100));
                } else {
                    assert!(statuses.remove(&status).is_some(), "걸리지 않은 것이 풀림");
                }
            }
            ServerMsg::Death { id } if id == self.id => {
                assert!(!self.dead);
                self.dead = true;
                self.statuses.clear();
            }
            ServerMsg::Death { id } => {
                let seen = self.others.get_mut(&id).expect("모르는 번호가 죽음");
                assert_eq!(seen.hp_pct, 0, "체력이 남았는데 죽음");
                if seen.monster.is_some() {
                    self.others.remove(&id);
                } else {
                    seen.dead = true;
                    seen.statuses.clear();
                }
            }
            // 쓰러져 있었으면 부활이고, 아니면 뛰어든 것이다.
            ServerMsg::Teleport { id, x, y } if id == self.id => {
                self.dead = false;
                self.pos = Some(Pos::new(x, y));
            }
            ServerMsg::Teleport { id, x, y } => {
                let seen = self.others.get_mut(&id).expect("모르는 번호가 옮겨 감");
                if std::mem::take(&mut seen.dead) {
                    seen.hp_pct = 100;
                }
                seen.pos = Pos::new(x, y);
                seen.tick = tick;
            }
            _ => {}
        }
    }

    /// `look`은 몬스터의 종류나, 플레이어가 손에 든 무기와 이름표에 보이는 것.
    fn enter(
        &mut self,
        id: u16,
        tick: u32,
        pos: Pos,
        dir: u8,
        hp_pct: u8,
        look: Result<u8, ((u8, u16), Life)>,
    ) {
        let (weapon, life) = look.err().unwrap_or_default();
        let seen = Seen {
            pos,
            dir,
            hp_pct,
            dead: hp_pct == 0,
            monster: look.ok(),
            weapon,
            life,
            statuses: Effects::new(),
            tick,
        };
        assert!(self.others.insert(id, seen).is_none(), "{id} 두 번 들어옴");
    }

    /// 사라지거나 순서가 바뀔 수 있는 통로.
    pub fn receive_datagram(&mut self, datagram: &[u8]) {
        let (tick, msgs) = decode_frame(datagram).unwrap();
        let [ServerMsg::Moves { moves }] = &msgs[..] else {
            panic!("데이터그램에는 Moves 하나만 들어 있어야 한다: {msgs:?}");
        };
        for m in moves {
            self.apply(tick, m);
        }
    }

    /// 브라우저(`remote-motion.ts`)와 같은 규칙이다.
    fn apply(&mut self, tick: u32, m: &protocol::Move) {
        if let Some(seen) = self.others.get_mut(&m.id)
            && tick > seen.tick
        {
            seen.pos = Pos::new(m.x, m.y);
            seen.dir = m.dir;
            seen.tick = tick;
        }
    }
}

/// `docs/combat.md`의 순서대로 왔는지. 접속하면서 받는 첫 묶음은 뺀다.
fn check_order(msgs: &[ServerMsg]) {
    let greeting = |msg: &&ServerMsg| {
        matches!(
            msg,
            ServerMsg::Welcome { .. }
                | ServerMsg::Stats { .. }
                | ServerMsg::Inventory { .. }
                | ServerMsg::Focus { .. }
                | ServerMsg::Boons { .. }
                | ServerMsg::Blocked { .. }
                | ServerMsg::Visited { .. }
                | ServerMsg::Cooldown { .. }
                | ServerMsg::Boss { .. }
                | ServerMsg::BossPoints { .. }
        )
    };
    let greeted = match msgs.first() {
        Some(ServerMsg::Welcome { .. }) => msgs.iter().take_while(greeting).count(),
        _ => 0,
    };
    // 막 보게 된 상대에게 걸려 있던 효과는 순서와 상관없이 그 상대와 함께 온다.
    let entered: HashSet<u16> = msgs
        .iter()
        .filter_map(|msg| match msg {
            ServerMsg::EnterPlayer { id, .. } | ServerMsg::EnterMonster { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let ranks: Vec<u8> = msgs[greeted..]
        .iter()
        .filter_map(|msg| match msg {
            ServerMsg::Reborn { .. } => Some(0),
            ServerMsg::Weapon { .. } | ServerMsg::Look { .. } | ServerMsg::Gear { .. } => Some(1),
            ServerMsg::SkillFx { .. } | ServerMsg::Slam { .. } | ServerMsg::Teleport { .. } => {
                Some(2)
            }
            ServerMsg::Hit { .. } => Some(3),
            ServerMsg::Status { id, .. } if entered.contains(id) => None,
            ServerMsg::Status { .. } => Some(4),
            ServerMsg::Death { .. } => Some(5),
            ServerMsg::Reward { .. } => Some(6),
            ServerMsg::LevelUp { .. } => Some(7),
            ServerMsg::Inventory { .. } => Some(INVENTORY),
            ServerMsg::Loot { .. } | ServerMsg::AutoSold { .. } | ServerMsg::Enhanced { .. } => {
                Some(9)
            }
            ServerMsg::Focus { .. } => Some(10),
            ServerMsg::Boons { .. } | ServerMsg::Boss { .. } | ServerMsg::BossPoints { .. } => {
                Some(11)
            }
            ServerMsg::Stats { .. } => Some(STATS),
            _ => None,
        })
        .collect();
    assert!(ranks.is_sorted(), "{msgs:?}");
    for once in [INVENTORY, STATS] {
        let sent = ranks.iter().filter(|&&rank| rank == once).count();
        assert!(sent <= 1, "한 틱에 한 번만: {msgs:?}");
    }
}

const INVENTORY: u8 = 8;
const STATS: u8 = 12;
