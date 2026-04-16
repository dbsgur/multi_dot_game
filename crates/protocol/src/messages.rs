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
    /// `effects`가 아니라 필살기 독의 비가 쓴 사람에게 건다.
    pub const RAIN: u8 = 18;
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
    /// 추가 무기 칸의 첫 번호. 11까지다.
    pub const EXTRA: u8 = 5;
}

/// 환생하며 고르는 은혜. `Rebirth`의 `boon`.
pub mod boon {
    /// 무기 칸과 함께 전념할 수 있는 무기를 하나씩 늘린다.
    pub const SLOT: u8 = 1;
    /// 고른 무기의 스킬 재사용 시간을 줄인다.
    pub const COOLDOWN: u8 = 2;
    /// 고른 무기의 공격력을 올린다.
    pub const POWER: u8 = 3;
    /// 이동 속도를 올린다.
    pub const SPEED: u8 = 4;
}

/// `Focus`의 `band`에서 특별한 값. 나머지는 이번 구간에 싸운 무기마다
/// `1 << (무기 번호 - 1)`을 더한 것이다.
pub mod focus_band {
    /// 아직 싸우지 않았다.
    pub const NONE: u16 = 0;
    /// 깨짐. 함께 전념할 수 있는 것은 많아야 여덟 종류라 아홉 비트가 모두 켜질 일이 없다.
    pub const BROKEN: u16 = 0x1FF;
}

/// 겉모습(`look`)에서 한 부분이 차지하는 비트.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookPart {
    /// 가장 낮은 비트의 자리.
    pub shift: u32,
    pub bits: u32,
}

impl LookPart {
    /// `look`에 적힌 이 부분의 번호.
    pub const fn of(self, look: u32) -> u32 {
        (look >> self.shift) & ((1 << self.bits) - 1)
    }

    /// 이 부분이 `value`번인 `look`의 비트.
    pub const fn put(self, value: u32) -> u32 {
        value << self.shift
    }

    /// 이 부분에 담을 수 있는 번호의 수.
    pub const fn room(self) -> usize {
        1 << self.bits
    }
}

/// 겉모습. `Welcome`, `EnterPlayer`, `Look`의 `look`.
/// 부분마다 `shared/data/looks.json`의 그 목록에서 몇 번째인지(0부터)를 적고, 나머지 비트는 0이다.
pub mod look {
    use super::LookPart;

    /// 인종. `races`.
    pub const RACE: LookPart = LookPart { shift: 0, bits: 2 };
    /// 성별. `sexes`.
    pub const SEX: LookPart = LookPart { shift: 2, bits: 1 };
    /// 머리. `hairs`.
    pub const HAIR: LookPart = LookPart { shift: 3, bits: 5 };
    /// 머리 색. `hair_colors`.
    pub const HAIR_COLOR: LookPart = LookPart { shift: 8, bits: 4 };
    /// 옷. `outfits`.
    pub const OUTFIT: LookPart = LookPart { shift: 12, bits: 2 };
    /// 옷 색. `outfit_colors`.
    pub const OUTFIT_COLOR: LookPart = LookPart { shift: 14, bits: 4 };
    /// 모든 부분. `looks.json`에 목록이 나오는 차례다.
    pub const PARTS: [LookPart; 6] = [RACE, SEX, HAIR, HAIR_COLOR, OUTFIT, OUTFIT_COLOR];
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
    /// 고른 칸에 바꿔 들 무기가 없다.
    pub const NO_SPARE: u8 = 15;
    /// 물약을 더 가질 수 없다.
    pub const POTION_FULL: u8 = 16;
    /// 체력이나 마력이 이미 가득해 물약을 쓸 필요가 없다.
    pub const ALREADY_FULL: u8 = 17;
    /// 차단은 100명까지다.
    pub const BLOCK_LIMIT: u8 = 18;
    /// 이 은혜는 더 고를 수 없다.
    pub const MAX_BOON: u8 = 19;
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
        /// 무기는 손, 예비, 열린 추가 칸에, 나머지는 맞는 칸에 낀다. 끼고 있던 것과 자리를 바꾼다.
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
        /// `slot` 칸의 무기를 손에 든다. `slot::SPARE`나 추가 칸이다.
        0x0F => Swap { slot: u8 },
        /// 1레벨로 돌아가고 은혜 하나를 얻는다. `boon`은 `boon`의 값이고,
        /// `weapon`은 `COOLDOWN`과 `POWER`일 때 무기 번호, 나머지는 0.
        0x10 => Rebirth { boon: u8, weapon: u8 },
        /// 안전지대에서, 가 본 다른 안전지대로 바로 간다. `zone`은 `shared/data/zones.json`의 `id`.
        0x11 => Travel { zone: u8 },
        /// 겉모습을 바꾼다. `look`은 `look`의 비트들이다.
        0x12 => Look { look: u32 },
    }
}

wire_struct! {
    /// 이동 하나. 7바이트.
    pub struct Move {
        id: u16,
        x: i16,
        y: i16,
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
        plus: u16,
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
            x: i16,
            y: i16,
            dir: u8,
            guest: bool,
            admin: bool,
            /// 내 겉모습. `look`의 비트들이다.
            look: u32,
            name: String,
        },
        0x02 => EnterPlayer {
            id: u16,
            x: i16,
            y: i16,
            dir: u8,
            level: u8,
            /// 0~100. 살아 있으면 1 이상.
            hp_pct: u8,
            /// 손에 든 무기의 item id.
            weapon: u8,
            /// 그 무기의 강화 수치.
            weapon_plus: u16,
            /// 낀 갑옷과 장신구의 item id. 없으면 0.
            armor: u8,
            accessory: u8,
            flags: u8,
            /// 환생한 횟수.
            rebirths: u16,
            /// 한 칸 걷는 데 걸리는 시간.
            step_ms: u16,
            /// 겉모습. `look`의 비트들이다.
            look: u32,
            name: String,
        },
        0x03 => EnterMonster { id: u16, kind: u8, x: i16, y: i16, dir: u8, hp_pct: u8 },
        0x04 => Leave { ids: Vec<u16> },
        /// WebTransport에서는 데이터그램으로 온다. 움직인 사람만 들어 있다.
        0x05 => Moves { moves: Vec<Move> },
        /// 내 `Step`에 대한 답. `ok`가 거짓이면 x, y로 되돌린다.
        0x06 => StepAck { seq: u16, x: i16, y: i16, ok: bool },
        /// 걷지 않고 자리가 바뀜(부활 등).
        0x07 => Teleport { id: u16, x: i16, y: i16 },
        0x08 => Chat { channel: u8, id: u16, name: String, text: String },
        0x09 => Stats {
            level: u8,
            exp: u32,
            exp_need: u32,
            hp: u32,
            max_hp: u32,
            mp: u16,
            max_mp: u16,
            atk: u32,
            def: u16,
            gold: u32,
            hp_potion: u8,
            mp_potion: u8,
        },
        0x0A => Hit { src: u16, dst: u16, amount: u32, kind: u8, hp_pct: u8 },
        0x0B => Death { id: u16 },
        /// `skill`은 `shared/data/skills.json`의 `id`.
        0x0C => SkillFx { src: u16, skill: u8, x: i16, y: i16 },
        /// 가진 장비 전부. 접속할 때와 하나라도 바뀔 때마다 온다.
        0x0D => Inventory { items: Vec<ItemStack> },
        /// 장비를 얻음. 새 `Inventory`가 먼저 온다.
        0x0E => Loot { uid: u32, item: u8 },
        /// `help`는 때린 몫보다 큰, 도운 몫을 받았는지.
        0x0F => Reward { exp: u32, gold: u32, help: bool },
        0x10 => LevelUp { id: u16, level: u8 },
        /// 보스 상태. `next_in`은 `WAITING`이면 나타날 때까지, `ALIVE`면 떠날 때까지 남은 초.
        /// `WAITING`이면 나머지는 의미가 없다.
        0x11 => Boss { state: u8, next_in: u16, id: u16, x: i16, y: i16, hp: u32, max_hp: u32 },
        /// 스킬이 받아들여짐. 접속할 때는 남아 있는 것마다 하나씩 온다.
        /// `skill`이 0이면 무기 교체, 254는 체력 물약, 255는 마력 물약이다.
        0x12 => Cooldown { skill: u8, ms: u32 },
        0x13 => Pong { t: u32 },
        0x14 => Kick { reason: u8, text: String },
        0x15 => Reject { code: u8 },
        0x16 => Enhanced { uid: u32, ok: bool, plus: u16 },
        /// 효과가 걸림. `ms`가 0이면 풀림. `value`는 백분율, `src`는 건 사람의 번호이고 모르면 0.
        0x17 => Status { id: u16, status: u8, value: u8, ms: u16, src: u16 },
        /// 보이는 사람(나 포함)이 손에 든 무기를 바꾸거나 강화함. `item`은 item id, `plus`는 강화 수치.
        0x18 => Weapon { id: u16, item: u8, plus: u16 },
        /// 전념 상태. `counts`는 무기 번호 순서로 쌓인 수 9개.
        /// `band`는 이번 구간에 싸운 무기들. 값은 `focus_band`.
        0x19 => Focus { counts: Vec<u8>, band: u16 },
        /// 보스가 곧 내려칠 자리. 가운데에서 `radius`칸까지.
        0x1A => Slam { x: i16, y: i16, radius: u8, ms: u16 },
        /// 보스와 함께 싸운 점수. `need`를 채우면 보상을 받는다.
        0x1B => BossPoints { points: u8, need: u8 },
        /// 가방이 가득 차 저절로 판 장비.
        0x1C => AutoSold { item: u8, plus: u16, gold: u32 },
        /// 차단한 사람 전부. 접속할 때와 바뀔 때 온다.
        0x1D => Blocked { names: Vec<String> },
        /// 보이는 사람(나 포함)이 환생함. 이제 1레벨이고, 같은 묶음의 나머지는 모두 환생한 뒤의 것이다.
        0x1E => Reborn { id: u16, rebirths: u16, step_ms: u16 },
        /// 내가 은혜마다 고른 횟수. 접속할 때와 환생할 때마다 온다.
        /// 두 목록은 무기 번호 순서로 9개. 모두 더하면 환생한 횟수다.
        0x1F => Boons { slots: u8, speed: u8, cooldowns: Vec<u8>, powers: Vec<u16> },
        /// 가 본 안전지대. `zones.json`에 나오는 차례대로 비트 하나씩이다. 접속할 때와 새로 갈 때 온다.
        0x20 => Visited { zones: u8 },
        /// 보이는 사람(나 포함)이 겉모습을 바꿈. `look`은 `look`의 비트들이다.
        0x21 => Look { id: u16, look: u32 },
        /// 보이는 사람(나 포함)이 낀 갑옷이나 장신구가 달라짐. item id이고 없으면 0.
        0x22 => Gear { id: u16, armor: u8, accessory: u8 },
    }
}
