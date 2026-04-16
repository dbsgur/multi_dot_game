//! 서버가 프로토콜의 약속과 게임 규칙을 지키는지 봇마다 검사한다. 여기서 나온 위반은 모두 서버 버그다.

mod audit;
mod boss;
mod effects;
mod fight;
mod focus;
mod gear;
mod own;
mod people;
mod rhythm;
mod seen;
mod social;
mod strike;
#[cfg(test)]
mod testing;
mod view;
mod vitals;

use serde::Serialize;

pub use own::Own;
pub use view::View;

macro_rules! violations {
    ($($name:ident => $label:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Violation { $($name),* }

        impl Violation {
            pub const ALL: &[Self] = &[$(Self::$name),*];

            pub fn label(self) -> &'static str {
                match self { $(Self::$name => $label),* }
            }
        }
    };
}

violations! {
    Decode => "해석할 수 없는 프레임",
    WelcomeOrder => "접속하자마자 오는 메시지의 순서가 다르거나 Welcome이 두 번 옴",
    TickBackwards => "스트림의 tick이 거꾸로 감",
    UnknownMove => "보이지 않는 id의 이동",
    ImpossibleMove => "없는 방향이거나 걸어서 갈 수 없는 자리",
    HeldMove => "죽었거나 묶인 캐릭터의 이동",
    HiddenPlayer => "가까이 있는 사람이 보이지 않음",
    HiddenMonster => "가까이 있는 몬스터가 보이지 않음",
    Vanished => "가까이 있던 사람이 까닭 없이 사라짐",
    WrongPosition => "보이는 자리가 실제 자리와 다름",
    WrongVitals => "보이는 레벨, 체력, 무기, 생사가 실제와 다름",
    GhostMonster => "다른 봇이 죽은 것을 본 몬스터가 남아 있음",
    SelfMove => "자기 자신의 이동",
    DuplicateEnter => "이미 보이는 id의 Enter",
    UnknownLeave => "보이지 않는 id의 Leave",
    LeaveAfterDeath => "Death로 끝난 몬스터의 Leave",
    DeadIdReused => "죽은 몬스터의 번호로 다시 나타남",
    PlayerCap => "보이는 플레이어가 50명을 넘음",
    MonsterCap => "보이는 몬스터가 64마리를 넘음",
    MonsterInTown => "마을 안의 몬스터",
    StrayMonster => "제 구역이 아니거나 몬스터를 놓지 않는 곳에서 한가한 몬스터",
    UnknownKind => "데이터에 없는 몬스터, 장비, 스킬",
    BadDatagram => "데이터그램이 Moves 하나가 아니거나 1,100바이트를 넘음",
    CombatOrder => "한 틱에 생긴 일의 순서가 다름",
    UnseenCombat => "보이는 캐릭터와 상관없는 전투 메시지",
    BadHit => "있을 수 없는 Hit",
    MissedHit => "스킬이나 비가 닿는데 맞지 않은 몬스터",
    BadHp => "체력 비율이 범위를 벗어나거나 피해량과 맞지 않음",
    WrongDamage => "피해량이 공격력에서 방어력을 뺀 것과 다름",
    UnknownDeath => "보이지 않거나 이미 죽은 캐릭터의 Death",
    DeathMismatch => "체력을 0으로 만든 Hit과 Death가 짝이 맞지 않음",
    BadLeap => "부활, 이동, 환생, 뛰어들기, 이동 스킬이 아닌데 옮겨지거나 엉뚱한 자리에 나타남",
    WrongSkill => "손에 든 무기의 스킬이 아니거나 아직 열리지 않은 스킬",
    TooSoon => "공격 간격이나 재사용 대기가 끝나기 전의 공격",
    BadStatus => "스킬로 설명되지 않는 상태 효과",
    HeldAttack => "기절하거나 얼어붙은 몬스터의 공격",
    BadBoss => "보스의 체력, 점수, 남은 시간, 소식, 내려치기가 규칙과 다름",
    MissingStats => "내 값이 바뀌었는데 Stats가 오지 않음",
    BadStats => "Stats가 레벨, 장비, 버프로 계산한 능력치와 다름",
    LostProgress => "레벨이나 경험치가 이유 없이 바뀜",
    UnexplainedVitals => "체력이나 마력이 이유 없이 바뀜",
    BadReward => "잡은 몬스터의 몫으로 나올 수 없는 보상",
    WrongPurse => "골드나 물약이 얻고 쓴 것과 맞지 않음",
    WrongGear => "장비가 이유 없이 생기거나 사라지거나 바뀜",
    BadGear => "번호가 겹치거나, 맞지 않는 칸에 있거나, 가방이 넘침",
    BadFocus => "전념이 싸운 무기와 맞지 않음",
    BadRebirth => "환생이나 그 거절이 규칙과 다르거나, 환생하며 바뀐 것이 맞지 않음",
    BadBoons => "은혜가 고른 것 하나만큼 늘지 않았거나 끝을 넘음",
    BadTravel => "안전지대 이동이 엉뚱한 곳으로 가거나, 들어주거나 거절한 까닭이 규칙과 다름",
    BadVisited => "가 본 안전지대가 발을 들인 곳과 다름",
    WrongDress => "보이는 갑옷이나 장신구가 그 칸에 낄 수 없는 것이거나, 실제와 다르거나, 바뀌지 않았는데 알림",
    BadLook => "고를 수 없는 겉모습이거나, 보이는 겉모습이 실제와 다르거나, 바꾼 것과 그 거절이 규칙과 다름",
    BadCooldown => "Cooldown이 요청한 적 없거나 정해진 시간과 다름",
    BadChat => "보이지 않는 사람의 말이거나 이름이 다름",
    BlockedChat => "차단한 사람의 말",
    WrongBlocks => "차단 목록이 요청한 것과 다름",
    DealTimeout => "5초 안에 답이 없는 거래, 환생, 이동, 차단, 겉모습 바꾸기",
    UnexpectedReject => "거절될 이유가 없는 요청의 거절",
    UnexpectedAck => "보낸 순서와 다른 StepAck",
    AckPosition => "받아들인 이동의 좌표가 예측과 다름",
    AckTimeout => "5초 안에 오지 않은 StepAck",
    ReviveTimeout => "죽고 5초 안에 부활하지 않음",
    UnexpectedPong => "보낸 적 없는 값의 Pong",
    PongTimeout => "5초 안에 오지 않은 Pong",
}

#[derive(Debug)]
pub struct Finding {
    pub kind: Violation,
    pub detail: String,
}

/// 찾아낸 위반.
#[derive(Debug, Default)]
pub struct Findings(Vec<Finding>);

impl Findings {
    pub fn add(&mut self, kind: Violation, detail: impl Into<String>) {
        self.0.push(Finding {
            kind,
            detail: detail.into(),
        });
    }

    /// `ok`가 아니면 위반이다.
    pub fn check(&mut self, ok: bool, kind: Violation, detail: impl FnOnce() -> String) {
        if !ok {
            self.add(kind, detail());
        }
    }

    pub fn drain(&mut self) -> impl Iterator<Item = Finding> {
        self.0.drain(..)
    }

    #[cfg(test)]
    pub fn kinds(&self) -> Vec<Violation> {
        self.0.iter().map(|found| found.kind).collect()
    }
}
