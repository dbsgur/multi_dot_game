use crate::wire::{wire_messages, wire_struct};

/// 방향. 화면 아래쪽이 y 증가 방향이다.
pub mod dir {
    pub const DOWN: u8 = 0;
    pub const UP: u8 = 1;
    pub const LEFT: u8 = 2;
    pub const RIGHT: u8 = 3;
}

/// `ServerMsg::Chat`의 `channel`.
pub mod channel {
    /// 주변 유저의 말.
    pub const SAY: u8 = 0;
    /// 나에게만 보이는 안내.
    pub const SYSTEM: u8 = 1;
    /// 맵 전체 공지.
    pub const NOTICE: u8 = 2;
}

/// `EnterPlayer`의 `flags` 비트.
pub mod player_flag {
    pub const DEAD: u8 = 1;
    pub const ADMIN: u8 = 2;
}

/// `Hit`의 `kind`.
pub mod hit_kind {
    pub const NORMAL: u8 = 0;
    pub const SKILL: u8 = 1;
    pub const HEAL: u8 = 2;
}

/// `Boss`의 `state`.
pub mod boss_state {
    pub const WAITING: u8 = 0;
    pub const ALIVE: u8 = 1;
}

/// `Status`의 `status`.
pub mod status {
    pub const FROZEN: u8 = 1;
    pub const GUARD: u8 = 2;
}

/// `Kick`의 `reason`.
pub mod kick {
    pub const BAD_TOKEN: u8 = 1;
    pub const VERSION: u8 = 2;
    /// 같은 캐릭터로 다른 곳에서 접속했다.
    pub const REPLACED: u8 = 3;
    pub const RATE_LIMIT: u8 = 4;
    pub const ADMIN: u8 = 5;
    pub const BANNED: u8 = 6;
    pub const SERVER_FULL: u8 = 7;
    pub const SHUTDOWN: u8 = 8;
    /// 받는 속도가 느려 보낼 것이 너무 쌓였다.
    pub const SLOW: u8 = 9;
}

/// `Reject`의 `code`.
pub mod reject {
    pub const OUT_OF_RANGE: u8 = 1;
    pub const NOT_ENOUGH_MP: u8 = 2;
    pub const COOLDOWN: u8 = 3;
    pub const SKILL_LOCKED: u8 = 4;
    pub const NOT_IN_TOWN: u8 = 5;
    pub const NOT_ENOUGH_GOLD: u8 = 6;
    pub const INVENTORY_FULL: u8 = 7;
    pub const WRONG_JOB: u8 = 8;
    pub const LEVEL_TOO_LOW: u8 = 9;
    pub const MAX_ENHANCE: u8 = 10;
    pub const CHAT_LIMIT: u8 = 11;
    pub const MUTED: u8 = 12;
    pub const NO_POTION: u8 = 13;
    pub const NOT_FOUND: u8 = 14;
}

wire_messages! {
    /// 브라우저 → 서버. 모두 요청일 뿐이고 판정은 서버가 한다.
    pub enum ClientMsg {
        /// 첫 메시지. `token`은 HTTP로 받은 접속용 토큰.
        0x01 => Hello { version: u8, token: String },
        /// 한 칸 이동 요청. `seq`는 1부터 1씩 증가하고 넘치면 0으로 돌아간다.
        0x02 => Step { seq: u16, dir: u8 },
        0x03 => Chat { text: String },
        /// 기본 공격.
        0x04 => Attack { target: u16 },
        /// `slot`은 0~2. 대상이 필요 없는 스킬은 `target`이 0.
        0x05 => Skill { slot: u8, target: u16 },
        0x06 => Equip { uid: u32 },
        0x07 => Unequip { uid: u32 },
        0x08 => Sell { uid: u32 },
        0x09 => Enhance { uid: u32 },
        /// `entry`는 `shared/data/shop.json`의 `id`.
        0x0A => Buy { entry: u8, count: u8 },
        /// 0은 체력 물약, 1은 마력 물약.
        0x0B => UsePotion { kind: u8 },
        /// `t`는 그대로 `Pong`에 담겨 돌아온다.
        0x0C => Ping { t: u32 },
        0x0D => Block { name: String, on: bool },
        0x0E => Report { name: String, reason: u8, text: String },
    }
}

wire_struct! {
    /// 이동 하나. 5바이트.
    pub struct Move {
        id: u16,
        x: u8,
        y: u8,
        dir: u8,
    }
}

wire_struct! {
    pub struct ItemStack {
        /// 캐릭터 안에서만 고유한 번호.
        uid: u32,
        /// `shared/data/items.json`의 `id`.
        item: u8,
        /// 강화 수치.
        plus: u8,
        equipped: bool,
    }
}

wire_messages! {
    /// 서버 → 브라우저.
    pub enum ServerMsg {
        0x01 => Welcome {
            version: u8,
            self_id: u16,
            /// `shared/map.bin`의 FNV-1a 32비트 해시. 다르면 새로고침해야 한다.
            map_hash: u32,
            x: u8,
            y: u8,
            dir: u8,
            job: u8,
            guest: bool,
            admin: bool,
            name: String,
        },
        0x02 => EnterPlayer {
            id: u16,
            x: u8,
            y: u8,
            dir: u8,
            job: u8,
            level: u8,
            /// 0~100. 살아 있으면 1 이상.
            hp_pct: u8,
            /// 장착한 무기의 item id. 없으면 0.
            weapon: u8,
            flags: u8,
            name: String,
        },
        0x03 => EnterMonster { id: u16, kind: u8, x: u8, y: u8, dir: u8, hp_pct: u8 },
        0x04 => Leave { ids: Vec<u16> },
        /// WebTransport에서는 데이터그램으로 온다. 움직인 사람만 들어 있다.
        0x05 => Moves { moves: Vec<Move> },
        /// 내 `Step`에 대한 답. `ok`가 거짓이면 x, y로 되돌린다.
        0x06 => StepAck { seq: u16, x: u8, y: u8, ok: bool },
        /// 걷지 않고 자리가 바뀜(부활 등).
        0x07 => Teleport { id: u16, x: u8, y: u8 },
        0x08 => Chat { channel: u8, id: u16, name: String, text: String },
        0x09 => Stats {
            level: u8,
            exp: u32,
            exp_need: u32,
            hp: u16,
            max_hp: u16,
            mp: u16,
            max_mp: u16,
            atk: u16,
            def: u16,
            gold: u32,
            hp_potion: u8,
            mp_potion: u8,
        },
        0x0A => Hit { src: u16, dst: u16, amount: u16, kind: u8, hp_pct: u8 },
        0x0B => Death { id: u16 },
        /// `skill`은 `shared/data/skills.json`의 `id`.
        0x0C => SkillFx { src: u16, skill: u8, x: u8, y: u8 },
        0x0D => Inventory { items: Vec<ItemStack> },
        0x0E => Loot { uid: u32, item: u8 },
        0x0F => Reward { exp: u32, gold: u32 },
        0x10 => LevelUp { id: u16, level: u8 },
        /// 보스 상태. `WAITING`이면 `next_in`만, `ALIVE`면 나머지만 의미가 있다.
        0x11 => Boss { state: u8, next_in: u16, id: u16, x: u8, y: u8, hp: u32, max_hp: u32 },
        /// 스킬이 받아들여짐.
        0x12 => Cooldown { slot: u8, ms: u32 },
        0x13 => Pong { t: u32 },
        0x14 => Kick { reason: u8, text: String },
        0x15 => Reject { code: u8 },
        0x16 => Enhanced { uid: u32, ok: bool, plus: u8 },
        0x17 => Status { id: u16, status: u8, ms: u16 },
    }
}
