use protocol::{ServerMsg, Wire, player_flag};

use crate::chat::ChatLimiter;
use crate::combat::Cooldowns;
use crate::data::Stats;
use crate::growth::exp_need;
use crate::map::Pos;
use crate::movement::StepQueue;
use crate::vitals::{Guard, Regen};

/// 저장되는 캐릭터 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterSave {
    pub name: String,
    pub job: u8,
    pub level: u8,
    /// 지금 레벨에서 쌓은 경험치.
    pub exp: u32,
    /// 최대치보다 크면 들어올 때 최대치로 맞춘다. 0이면 마을에서 체력과 마력을 채우고 시작한다.
    pub hp: u16,
    pub mp: u16,
    pub guest: bool,
    pub admin: bool,
    /// 아직 한 번도 들어온 적이 없으면 `None`이고, 마을에서 시작한다.
    pub pos: Option<Pos>,
    pub dir: u8,
}

impl CharacterSave {
    pub fn new_guest(name: String, job: u8) -> Self {
        Self {
            name,
            job,
            level: 1,
            exp: 0,
            hp: u16::MAX,
            mp: u16::MAX,
            guest: true,
            admin: false,
            pos: None,
            dir: protocol::dir::DOWN,
        }
    }
}

pub(crate) struct Player {
    pub id: u16,
    pub name: String,
    pub job: u8,
    pub level: u8,
    pub exp: u32,
    pub stats: Stats,
    pub hp: u16,
    pub mp: u16,
    pub guest: bool,
    pub admin: bool,
    pub pos: Pos,
    pub dir: u8,
    pub steps: StepQueue,
    /// 이 틱까지 그대로 서 있으면 마지막 위치를 한 번 더 알린다.
    pub settle_at: Option<u32>,
    pub chat: ChatLimiter,
    pub cooldowns: Cooldowns,
    pub regen: Regen,
    pub guard: Option<Guard>,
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

    pub fn def(&self) -> u16 {
        match &self.guard {
            Some(guard) => guard.raise(self.stats.def),
            None => self.stats.def,
        }
    }

    pub fn send_stats_if_changed(&mut self) {
        let stats = ServerMsg::Stats {
            level: self.level,
            exp: self.exp,
            exp_need: exp_need(self.level),
            hp: self.hp,
            max_hp: self.stats.max_hp,
            mp: self.mp,
            max_mp: self.stats.max_mp,
            atk: self.stats.atk,
            def: self.def(),
            gold: 0,
            hp_potion: 0,
            mp_potion: 0,
        };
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
            job: self.job,
            level: self.level,
            hp_pct: self.hp_pct(),
            weapon: 0,
            flags,
            name: self.name.clone(),
        }
    }

    pub fn save(&self) -> CharacterSave {
        CharacterSave {
            name: self.name.clone(),
            job: self.job,
            level: self.level,
            exp: self.exp,
            hp: self.hp,
            mp: self.mp,
            guest: self.guest,
            admin: self.admin,
            pos: Some(self.pos),
            dir: self.dir,
        }
    }
}

/// 남에게 보이는 체력. 살아 있으면 1 이상이다.
pub(crate) fn percent(hp: u16, max_hp: u16) -> u8 {
    if hp == 0 {
        return 0;
    }
    (u32::from(hp) * 100 / u32::from(max_hp)).max(1) as u8
}
