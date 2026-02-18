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
    /// 맵 전체에 알림. `name`이 "공지"면 운영자의 공지이고, 비어 있으면 보스 소식이다.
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
    /// 화상, 출혈, 독처럼 1초마다 들어가는 피해.
    pub const OVER_TIME: u8 = 3;
    /// 보호막이 모두 막았다. `amount`는 막은 양.
    pub const BLOCKED: u8 = 4;
}

/// `Boss`의 `state`.
pub mod boss_state {
    pub const WAITING: u8 = 0;
    pub const ALIVE: u8 = 1;
}

/// `Status`의 `status`. 이름은 `shared/data/skills.json`의 `effects[].kind`와 같다.
pub mod status {
    pub const ATK_UP: u8 = 1;
    pub const DEF_UP: u8 = 2;
    pub const ATK_DOWN: u8 = 3;
    pub const DEF_DOWN: u8 = 4;
    pub const HASTE: u8 = 5;
    pub const SLOW: u8 = 6;
    pub const ROOT: u8 = 7;
    pub const STUN: u8 = 8;
    pub const FREEZE: u8 = 9;
    pub const BURN: u8 = 10;
    pub const BLEED: u8 = 11;
    pub const POISON: u8 = 12;
    pub const TAUNT: u8 = 13;
    pub const REDUCE: u8 = 14;
    pub const SHIELD: u8 = 15;
    pub const REFLECT: u8 = 16;
    pub const REGEN: u8 = 17;
}

/// 장비 칸. `ItemStack`과 `Equip`의 `slot`.
pub mod slot {
    pub const BAG: u8 = 0;
    /// 손에 든 무기. 비울 수 없다.
    pub const MAIN: u8 = 1;
    /// 예비 무기.
    pub const SPARE: u8 = 2;
    pub const ARMOR: u8 = 3;
    pub const ACCESSORY: u8 = 4;
}

/// `Report`의 `reason`.
pub mod report {
    pub const ABUSE: u8 = 0;
    pub const SPAM: u8 = 1;
    pub const CHEATING: u8 = 2;
    pub const OTHER: u8 = 3;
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
    /// 스스로 탈퇴했다.
    pub const DELETED: u8 = 10;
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
    /// 싸우는 중이라 갑옷이나 가방 속 무기로 바꿀 수 없다.
    pub const IN_COMBAT: u8 = 8;
    pub const LEVEL_TOO_LOW: u8 = 9;
    pub const MAX_ENHANCE: u8 = 10;
    pub const CHAT_LIMIT: u8 = 11;
    pub const MUTED: u8 = 12;
    pub const NO_POTION: u8 = 13;
    pub const NOT_FOUND: u8 = 14;
    /// 예비 무기가 없다.
    pub const NO_SPARE: u8 = 15;
    /// 물약을 더 가질 수 없다.
    pub const POTION_FULL: u8 = 16;
    /// 체력이나 마력이 이미 가득해 물약을 쓸 필요가 없다.
    pub const ALREADY_FULL: u8 = 17;
    /// 차단은 100명까지다.
    pub const BLOCK_LIMIT: u8 = 18;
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
        /// `skill`은 `shared/data/skills.json`의 `id`. 고른 대상이 없으면 `target`은 0.
        0x05 => Skill { skill: u8, target: u16 },
        /// 무기는 `slot::MAIN`이나 `slot::SPARE`, 나머지는 맞는 칸에 낀다. 끼고 있던 것과 자리를 바꾼다.
        0x06 => Equip { uid: u32, slot: u8 },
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
        /// 손에 든 무기와 예비 무기를 바꾼다.
        0x0F => Swap {},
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
        /// `slot`의 값.
        slot: u8,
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
            guest: bool,
            admin: bool,
            name: String,
        },
        0x02 => EnterPlayer {
            id: u16,
            x: u8,
            y: u8,
            dir: u8,
            level: u8,
            /// 0~100. 살아 있으면 1 이상.
            hp_pct: u8,
            /// 손에 든 무기의 item id.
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
        /// 가진 장비 전부. 접속할 때와 하나라도 바뀔 때마다 온다.
        0x0D => Inventory { items: Vec<ItemStack> },
        /// 장비를 얻음. 새 `Inventory`가 먼저 온다.
        0x0E => Loot { uid: u32, item: u8 },
        /// `help`는 때린 몫보다 큰, 도운 몫을 받았는지.
        0x0F => Reward { exp: u32, gold: u32, help: bool },
        0x10 => LevelUp { id: u16, level: u8 },
        /// 보스 상태. `next_in`은 `WAITING`이면 나타날 때까지, `ALIVE`면 떠날 때까지 남은 초.
        /// `WAITING`이면 나머지는 의미가 없다.
        0x11 => Boss { state: u8, next_in: u16, id: u16, x: u8, y: u8, hp: u32, max_hp: u32 },
        /// 스킬이 받아들여짐. 접속할 때는 남아 있는 것마다 하나씩 온다.
        /// `skill`이 0이면 무기 교체, 254는 체력 물약, 255는 마력 물약이다.
        0x12 => Cooldown { skill: u8, ms: u32 },
        0x13 => Pong { t: u32 },
        0x14 => Kick { reason: u8, text: String },
        0x15 => Reject { code: u8 },
        0x16 => Enhanced { uid: u32, ok: bool, plus: u8 },
        /// 효과가 걸림. `ms`가 0이면 풀림. `value`는 백분율, `src`는 건 사람의 번호이고 모르면 0.
        0x17 => Status { id: u16, status: u8, value: u8, ms: u16, src: u16 },
        /// 보이는 사람(나 포함)이 손에 든 무기를 바꿈. `item`은 item id.
        0x18 => Weapon { id: u16, item: u8 },
        /// 전념 상태. `counts`는 무기 번호 순서로 쌓인 수 9개.
        /// `band`는 이번 구간에 싸운 무기: 0은 아직 없음, 1~9는 무기 번호, 255는 깨짐.
        0x19 => Focus { counts: Vec<u8>, band: u8 },
        /// 보스가 곧 내려칠 자리. 가운데에서 `radius`칸까지.
        0x1A => Slam { x: u8, y: u8, radius: u8, ms: u16 },
        /// 보스와 함께 싸운 점수. `need`를 채우면 보상을 받는다.
        0x1B => BossPoints { points: u8, need: u8 },
        /// 가방이 가득 차 저절로 판 장비.
        0x1C => AutoSold { item: u8, plus: u8, gold: u32 },
        /// 차단한 사람 전부. 접속할 때와 바뀔 때 온다.
        0x1D => Blocked { names: Vec<String> },
    }
}
