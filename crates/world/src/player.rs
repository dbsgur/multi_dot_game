use protocol::{ItemStack, ServerMsg, Wire, player_flag};

use crate::bag::{Bag, starting_weapon};
use crate::chat::{Blocklist, ChatLimiter};
use crate::combat::Cooldowns;
use crate::focus::{Focus, FocusTrack};
use crate::growth::exp_need;
use crate::help::HelpMarks;
use crate::look::Look;
use crate::map::Pos;
use crate::movement::StepQueue;
use crate::rebirth::Boons;
use crate::stats::Stats;
use crate::status::Statuses;
use crate::travel::Visited;
use crate::vitals::Regen;

/// 무기 종류의 수. 종류의 번호는 1부터다.
pub const WEAPON_KINDS: u8 = 9;
/// 새 캐릭터가 가진 체력 물약.
const FIRST_POTIONS: u8 = 5;

/// 저장되는 캐릭터 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterSave {
    pub name: String,
    pub level: u8,
    /// 지금 레벨에서 쌓은 경험치.
    pub exp: u32,
    /// 최대치보다 크면 들어올 때 최대치로 맞춘다. 0이면 마을에서 체력과 마력을 채우고 시작한다.
    pub hp: u32,
    pub mp: u16,
    pub guest: bool,
    pub admin: bool,
    /// 아직 한 번도 들어온 적이 없으면 `None`이고, 마을에서 시작한다.
    pub pos: Option<Pos>,
    pub dir: u8,
    pub gold: u32,
    pub hp_potion: u8,
    pub mp_potion: u8,
    /// 가진 장비 전부.
    pub items: Vec<ItemStack>,
    /// 다음에 얻을 장비의 번호. 팔아도 다시 쓰지 않는다.
    pub next_uid: u32,
    pub focus: Focus,
    /// 차단한 사람의 이름. 최대 100.
    pub blocked: Vec<String>,
    pub boons: Boons,
    /// 가 본 안전지대. `zones.json`에 나오는 차례대로 비트 하나씩이다.
    pub visited: u8,
    pub look: Look,
}

impl CharacterSave {
    /// `weapon`(1~9)의 1단계 일반 무기를 든 새 캐릭터. 겉모습은 기본값이다.
    pub fn new_guest(name: String, weapon: u8) -> Self {
        Self {
            name,
            level: 1,
            exp: 0,
            hp: u16::MAX.into(),
            mp: u16::MAX,
            guest: true,
            admin: false,
            pos: None,
            dir: protocol::dir::DOWN,
            gold: 0,
            hp_potion: FIRST_POTIONS,
            mp_potion: 0,
            items: vec![starting_weapon(1, weapon)],
            next_uid: 2,
            focus: Focus::default(),
            blocked: Vec::new(),
            boons: Boons::default(),
            visited: 1,
            look: Look::default(),
        }
    }
}

pub(crate) struct Player {
    pub id: u16,
    pub name: String,
    pub level: u8,
    pub exp: u32,
    pub stats: Stats,
    pub hp: u32,
    pub mp: u16,
    pub guest: bool,
    pub admin: bool,
    pub pos: Pos,
    pub dir: u8,
    pub gold: u32,
    pub hp_potion: u8,
    pub mp_potion: u8,
    pub bag: Bag,
    /// 남들이 알고 있는, 손에 든 무기의 장비 번호와 강화 수치.
    pub shown_weapon: (u8, u16),
    /// 남들이 알고 있는, 낀 갑옷과 장신구의 장비 번호. 없으면 0.
    pub shown_gear: (u8, u8),
    pub look: Look,
    /// 마지막으로 겉모습을 바꾼 틱.
    pub looked_at: Option<u32>,
    pub focus: FocusTrack,
    pub boons: Boons,
    pub steps: StepQueue,
    /// 마지막으로 칸을 옮긴 틱.
    pub moved_at: Option<u32>,
    /// 이 틱까지 그대로 서 있으면 마지막 위치를 한 번 더 알린다.
    pub settle_at: Option<u32>,
    pub visited: Visited,
    /// 마지막으로 안전지대를 건너간 틱.
    pub travelled_at: Option<u32>,
    pub chat: ChatLimiter,
    /// 이 틱부터 다시 말할 수 있다.
    pub muted_until: u32,
    pub blocked: Blocklist,
    pub cooldowns: Cooldowns,
    pub regen: Regen,
    pub statuses: Statuses,
    /// 이 사람을 도운 사람들.
    pub helped_by: HelpMarks,
    /// 죽어 있으면 부활할 틱.
    pub revive_at: Option<u32>,
    /// 마지막으로 보낸 `Stats`.
    pub sent_stats: Option<ServerMsg>,
    /// 다음 틱에 보낼 프레임.
    pub out: Vec<u8>,
}

impl Player {
    pub fn send(&mut self, msg: &ServerMsg) {
        msg.put(&mut self.out);
    }

    pub fn is_dead(&self) -> bool {
        self.revive_at.is_some()
    }

    pub fn hp_pct(&self) -> u8 {
        percent(self.hp, self.stats.max_hp)
    }

    pub fn fill(&mut self) {
        self.hp = self.stats.max_hp;
        self.mp = self.stats.max_mp;
    }

    /// 지금 적용되는 공격력. 때릴 때는 언제나 이 값을 쓴다.
    pub fn atk(&self) -> u32 {
        self.statuses.atk(self.stats.atk)
    }

    /// 지금 적용되는 방어력. 맞을 때는 언제나 이 값을 쓴다.
    pub fn def(&self) -> u16 {
        self.statuses.def(self.stats.def)
    }

    pub fn stats_msg(&self) -> ServerMsg {
        ServerMsg::Stats {
            level: self.level,
            exp: self.exp,
            exp_need: exp_need(self.level),
            hp: self.hp,
            max_hp: self.stats.max_hp,
            mp: self.mp,
            max_mp: self.stats.max_mp,
            atk: self.atk(),
            def: self.def(),
            gold: self.gold,
            hp_potion: self.hp_potion,
            mp_potion: self.mp_potion,
        }
    }

    pub fn send_stats_if_changed(&mut self) {
        let stats = self.stats_msg();
        if self.sent_stats.as_ref() != Some(&stats) {
            self.send(&stats);
            self.sent_stats = Some(stats);
        }
    }

    pub fn enter_msg(&self) -> ServerMsg {
        let mut flags = 0;
        if self.admin {
            flags |= player_flag::ADMIN;
        }
        if self.is_dead() {
            flags |= player_flag::DEAD;
        }
        ServerMsg::EnterPlayer {
            id: self.id,
            x: self.pos.x,
            y: self.pos.y,
            dir: self.dir,
            level: self.level,
            hp_pct: self.hp_pct(),
            weapon: self.bag.hand().item,
            weapon_plus: self.bag.hand().plus,
            armor: self.bag.dress().0,
            accessory: self.bag.dress().1,
            flags,
            rebirths: self.boons.rebirths(),
            step_ms: self.boons.step_ms(),
            look: self.look.bits(),
            name: self.name.clone(),
        }
    }

    pub fn save(&self) -> CharacterSave {
        CharacterSave {
            name: self.name.clone(),
            level: self.level,
            exp: self.exp,
            hp: self.hp,
            mp: self.mp,
            guest: self.guest,
            admin: self.admin,
            pos: Some(self.pos),
            dir: self.dir,
            gold: self.gold,
            hp_potion: self.hp_potion,
            mp_potion: self.mp_potion,
            items: self.bag.items().to_vec(),
            next_uid: self.bag.next_uid(),
            focus: self.focus.saved(),
            blocked: self.blocked.names(),
            boons: self.boons,
            visited: self.visited.saved(),
            look: self.look,
        }
    }
}

/// 남에게 보이는 체력. 살아 있으면 1 이상이다.
pub(crate) fn percent(hp: u32, max_hp: u32) -> u8 {
    if hp == 0 {
        return 0;
    }
    (u64::from(hp) * 100 / u64::from(max_hp)).max(1) as u8
}
