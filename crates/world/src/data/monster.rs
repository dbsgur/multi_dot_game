use serde::Deserialize;

use super::{Check, ensure, read};
use crate::growth::MAX_LEVEL;
use crate::map::Pos;
use crate::monster::LEASH;
use crate::zone::{Zone, zone_at};

/// 몬스터는 플레이어와 번호를 나눠 쓴다. 번호는 65,535개이고 사람은 5,000명까지 들어온다.
const MAX_MONSTERS: usize = 20_000;

/// 몬스터 종류.
#[derive(Clone, Deserialize)]
pub(crate) struct Kind {
    pub id: u8,
    pub level: u8,
    pub zone: Zone,
    pub hp: u32,
    pub atk: u16,
    pub def: u16,
    /// 0이면 먼저 공격하지 않는다.
    pub aggro_range: u8,
    pub attack_range: u8,
    pub move_ticks: u32,
    pub attack_ticks: u32,
    /// 맵에 놓을 수. 보스는 표가 아니라 시간에 따라 나오므로 0이다.
    pub count: usize,
    pub group: usize,
    pub respawn_ticks: u32,
    /// 경험치와 골드를 레벨에 맞는 양의 몇 % 주는지.
    #[serde(default = "usual_reward")]
    pub reward: u32,
    /// 방어력이 아무리 높아도 공격력에 이것을 곱한 만큼은 다친다.
    #[serde(default)]
    pub min_damage_ratio: f64,
    #[serde(skip)]
    boss: bool,
}

fn usual_reward() -> u32 {
    100
}

impl Kind {
    pub fn is_boss(&self) -> bool {
        self.boss
    }
}

/// 보스의 규칙. 뜻은 `docs/game-rules.md`의 "보스"에 있다.
#[derive(Deserialize)]
pub(crate) struct Boss {
    id: u8,
    pub name: String,
    level: u8,
    pub hp_base: u32,
    /// 참여 중인 사람마다 레벨의 제곱에 곱해 최대 체력에 더한다.
    pub hp_per_level_sq: u32,
    atk: u16,
    def: u16,
    x: i16,
    y: i16,
    pub interval_ticks: u32,
    pub lifetime_ticks: u32,
    pub roam_radius: u8,
    pub aim_radius: u8,
    pub arena_radius: u8,
    /// 마지막으로 참여한 뒤 이만큼은 참여 중으로 친다.
    pub active_ticks: u32,
    /// 아무도 참여하지 않은 지 이만큼 지나면 체력과 점수를 처음으로 되돌린다.
    pub reset_ticks: u32,
    move_ticks: u32,
    attack_range: u8,
    attack_ticks: u32,
    min_damage_ratio: f64,
    pub slam_every_ticks: u32,
    pub slam_warning_ticks: u32,
    pub slam_radius: u8,
    pub far_slam_radius: u8,
    pub slam_atk: u16,
    pub reward_window_ticks: u32,
    pub reward_min_windows: u8,
    pub reward_exp_ratio: f64,
    pub reward_exp_min: u32,
    pub reward_gold_per_level: u32,
    pub reward_grade_chance: [f64; 3],
}

impl Boss {
    /// 보스가 나타나는 칸.
    pub fn altar(&self) -> Pos {
        Pos::new(self.x, self.y)
    }

    /// 제단에서 내려치기가 닿을 수 있는 가장 먼 거리. 가장 멀리 있는 참여자를 노린 것도 그 둘레를 때린다.
    pub fn slam_reach(&self) -> u8 {
        self.arena_radius + self.far_slam_radius
    }
}

/// 함께 잡았을 때 보상을 나누는 값. 식은 `docs/weapons.md`의 "보상 나누기"에 있다.
#[derive(Deserialize)]
pub(crate) struct Share {
    pub together: f64,
    pub help_min: f64,
    /// 도움 표시가 적어도 이만큼 남는다.
    pub help_ticks: u32,
    /// 바깥 땅에서는 도운 상대에게서 이 칸 안에 있어야 도운 것으로 친다.
    pub help_reach: u8,
    /// 이 구역까지의 몬스터는 한 대만 때려도 도운 것으로 친다.
    pub touch_zone: Zone,
    /// 내 레벨보다 이만큼 높은 몬스터까지만 제값을 받는다.
    pub level_gap: u8,
}

#[derive(Deserialize)]
pub(super) struct Monsters {
    pub monsters: Vec<Kind>,
    pub boss: Boss,
    pub share: Share,
    pub grade_drop_chance: [f64; 3],
}

pub(super) fn parse(text: &str) -> Result<Monsters, String> {
    let mut file: Monsters = read("monsters", text)?;
    file.boss.check()?;
    file.share.check()?;
    ensure(
        file.grade_drop_chance.iter().all(|&c| c >= 0.0)
            && file.grade_drop_chance.iter().sum::<f64>() <= 1.0,
        "monsters: grade_drop_chance must add up to at most 1",
    )?;
    for (index, kind) in file.monsters.iter().enumerate() {
        kind.check()?;
        let same = |other: &Kind| other.id == kind.id;
        let check = Check {
            what: "monster",
            id: kind.id,
        };
        check.ensure(
            kind.id != file.boss.id && !file.monsters[..index].iter().any(same),
            "id is used twice",
        )?;
    }
    if file.monsters.iter().map(|kind| kind.count).sum::<usize>() > MAX_MONSTERS {
        return Err(format!("monsters: more than {MAX_MONSTERS}"));
    }
    file.monsters.push(file.boss.kind());
    Ok(file)
}

impl Kind {
    fn check(&self) -> Result<(), String> {
        let check = Check {
            what: "monster",
            id: self.id,
        };
        check.ensure(
            (1..=MAX_LEVEL).contains(&self.level),
            "level must be between 1 and 30",
        )?;
        check.ensure(!self.zone.is_safe(), "its zone must not be a safe one")?;
        check.ensure(
            self.hp > 0 && self.group > 0 && self.attack_range > 0 && self.count > 0,
            "hp, group, count and attack_range must be positive",
        )?;
        check.ensure(
            self.move_ticks > 0 && self.attack_ticks > 0 && self.respawn_ticks > 0,
            "move_ticks, attack_ticks and respawn_ticks must be positive",
        )?;
        check.ensure(
            (1..=10_000).contains(&self.reward) && (0.0..=1.0).contains(&self.min_damage_ratio),
            "reward or min_damage_ratio is out of range",
        )?;
        check.ensure(
            self.aggro_range <= LEASH,
            "aggro_range is longer than the leash",
        )
    }
}

impl Boss {
    /// 보스도 다른 몬스터와 같은 길로 맞고 때린다.
    fn kind(&self) -> Kind {
        Kind {
            id: self.id,
            level: self.level,
            zone: zone_at(self.altar()),
            hp: self.hp_base,
            atk: self.atk,
            def: self.def,
            aggro_range: self.aim_radius,
            attack_range: self.attack_range,
            move_ticks: self.move_ticks,
            attack_ticks: self.attack_ticks,
            count: 0,
            group: 1,
            respawn_ticks: self.interval_ticks,
            reward: usual_reward(),
            min_damage_ratio: self.min_damage_ratio,
            boss: true,
        }
    }

    fn check(&self) -> Result<(), String> {
        let check = Check {
            what: "boss",
            id: self.id,
        };
        check.ensure(
            self.id > 0 && !self.name.is_empty(),
            "needs an id and a name",
        )?;
        check.ensure(
            (1..=MAX_LEVEL).contains(&self.level),
            "level must be between 1 and 30",
        )?;
        check.ensure(
            !zone_at(self.altar()).is_safe(),
            "the altar must be outside the safe zones",
        )?;
        check.ensure(
            self.hp_base > 0 && self.hp_per_level_sq <= 1000,
            "hp must be positive and fit in u32 with a full house",
        )?;
        let ticks = [
            self.lifetime_ticks,
            self.active_ticks,
            self.move_ticks,
            self.attack_ticks,
            self.slam_warning_ticks,
            self.reward_window_ticks,
        ];
        check.ensure(
            ticks.iter().all(|&ticks| ticks > 0),
            "every length of time must be positive",
        )?;
        check.ensure(
            self.reset_ticks >= self.active_ticks,
            "it must not start over while someone still counts as fighting",
        )?;
        check.ensure(
            self.slam_warning_ticks < self.slam_every_ticks,
            "a slam must land before the next one",
        )?;
        // 남은 시간은 초 단위 u16으로 알린다.
        check.ensure(
            self.lifetime_ticks < self.interval_ticks
                && self.interval_ticks / crate::TICKS_PER_SEC <= u32::from(u16::MAX),
            "it must leave before it comes again",
        )?;
        check.ensure(
            0 < self.attack_range
                && self.roam_radius <= self.aim_radius
                && self.aim_radius <= self.arena_radius,
            "roam, aim and arena must grow in this order",
        )?;
        check.ensure(
            (0.0..=1.0).contains(&self.min_damage_ratio),
            "min_damage_ratio must be between 0 and 1",
        )?;
        check.ensure(
            self.reward_min_windows > 0
                && u32::from(self.reward_min_windows) * self.reward_window_ticks
                    <= self.lifetime_ticks,
            "there must be time to earn the reward",
        )?;
        check.ensure(
            self.reward_exp_ratio >= 0.0
                && (self.reward_grade_chance.iter().sum::<f64>() - 1.0).abs() < 1e-6,
            "reward_grade_chance must add up to 1",
        )
    }
}

impl Share {
    fn check(&self) -> Result<(), String> {
        ensure(
            self.together >= 1.0
                && (0.0..=1.0).contains(&self.help_min)
                && self.help_ticks > 0
                && self.help_reach > 0,
            "share: together must be at least 1 and help_min between 0 and 1",
        )
    }
}
