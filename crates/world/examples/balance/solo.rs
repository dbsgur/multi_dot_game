//! 혼자: 30레벨까지, 새내기의 10분, 같은 레벨과의 한 판.

use std::fmt;

use protocol::ServerMsg;
use world::{CharacterSave, Pos, TICKS_PER_SEC};

use crate::common::rules::{Kind, Rules};
use crate::party::{Party, Stage};
use crate::usual;

pub const BANDS: [(u8, u8); 6] = [(1, 5), (6, 10), (11, 15), (16, 20), (21, 25), (26, 29)];
const TICKS_PER_HOUR: u32 = 3600 * TICKS_PER_SEC;
/// 이 시간이 지나도 30레벨이 못 되면 그만둔다.
const GIVE_UP: u32 = 30 * TICKS_PER_HOUR;

/// 레벨 구간별 기록.
#[derive(Default)]
pub struct Record {
    ticks: [u32; BANDS.len()],
    kills: [u32; BANDS.len()],
    deaths: [u32; BANDS.len()],
    by_kind: [[u32; 16]; BANDS.len()],
    drunk: [u32; 2],
    /// 10레벨, 20레벨이 되었을 때와 끝났을 때의 무기와 갑옷.
    gear: Vec<String>,
}

impl Record {
    pub fn hours(&self) -> f64 {
        f64::from(self.ticks.iter().sum::<u32>()) / f64::from(TICKS_PER_HOUR)
    }

    pub fn deaths(&self) -> u32 {
        self.deaths.iter().sum()
    }

    pub fn print(&self, weapon: &str, seed: u64, rules: &Rules) {
        let kills: u32 = self.kills.iter().sum();
        println!(
            "{weapon} #{seed}: {:.1}시간, {kills}마리, {}번 죽음, 물약 {}+{}, 장비 {}",
            self.hours(),
            self.deaths(),
            self.drunk[0],
            self.drunk[1],
            self.gear.join(" → ")
        );
        for (band, (from, to)) in BANDS.iter().enumerate() {
            let minutes = f64::from(self.ticks[band]) / f64::from(60 * TICKS_PER_SEC);
            let kinds = &self.by_kind[band];
            let favorite = (0..kinds.len()).max_by_key(|&kind| kinds[kind]).unwrap();
            let name = match kinds[favorite] {
                0 => "-",
                _ => &rules.kind(favorite as u8).name,
            };
            println!(
                "    {from:>2}~{to:<2} {:>5.1} /{minutes:>6.0} /{:>3} / {name}",
                f64::from(self.kills[band]) / minutes.max(0.1),
                self.deaths[band],
            );
        }
    }
}

/// 1레벨에서 시작해 30레벨이 될 때까지 혼자 사냥한다.
pub fn level_up(stage: &Stage, weapon: u8, seed: u64) -> Record {
    let save = CharacterSave::new_guest("사냥꾼".into(), weapon);
    let mut party = Party::new(stage, vec![save], seed, None);
    let mut record = Record::default();
    let mut fear = None;
    let mut prey = &stage.rules.monsters[0];
    while party.now < GIVE_UP {
        let bot = &mut party.bots[0];
        let level = bot.me.stats.level;
        let Some(band) = BANDS.iter().position(|&(_, to)| level <= to) else {
            break;
        };
        if record.gear.len() < usize::from(level / 10) {
            record.gear.push(gear_of(&party));
        }
        let bot = &mut party.bots[0];
        if !bot.me.dead {
            let shopping = bot.in_town() && bot.shop();
            if !shopping {
                let home = bot.in_town();
                party.going_home = !home && (party.going_home || bot.has_errand());
                if bot.now.is_multiple_of(10) {
                    prey = bot.best_prey(fear);
                }
                bot.dress();
                let toll = bot.cost_of(prey).toll / f64::from(bot.me.stats.max_hp);
                party.hunt(prey, (toll * 1.4).clamp(0.35, 0.9));
            }
        }
        let bot = &party.bots[0];
        let target = bot.target.and_then(|id| bot.me.monsters.get(&id));
        let kind = target.map_or(0, |monster| usize::from(monster.kind));
        party.tick(|_, bot, msg| match *msg {
            ServerMsg::Reward { .. } => {
                record.kills[band] += 1;
                record.by_kind[band][kind] += 1;
            }
            ServerMsg::Death { id } if id == bot.me.id => {
                record.deaths[band] += 1;
                fear = Some((level, bot.hurt_by));
            }
            _ => {}
        });
        record.ticks[band] += 1;
    }
    record.gear.push(gear_of(&party));
    record.drunk = party.bots[0].drunk;
    record
}

/// 손에 든 무기와 갑옷: "공격력+강화/방어력+강화".
fn gear_of(party: &Party) -> String {
    let bot = &party.bots[0];
    let worn = |slot: u8| {
        let own = bot.me.items.iter().find(|own| own.slot == slot);
        own.map_or("없음".into(), |own| {
            let item = bot.rules.item(own.item);
            format!("{}+{}", item.atk + item.def, own.plus)
        })
    };
    use protocol::slot::{ARMOR, MAIN};
    format!("{}/{}", worn(MAIN), worn(ARMOR))
}

/// 처음 10분 동안 가장 가까운 몬스터만 때린다. 쉬지도, 스킬을 쓰지도 않는다.
pub struct Newcomer {
    kills: u32,
    level: u8,
    /// 죽었을 때의 내 레벨과 나를 죽인 몬스터의 레벨.
    deaths: Vec<(u8, u8)>,
}

pub fn first_ten_minutes(stage: &Stage, weapon: u8, seed: u64) -> Newcomer {
    let save = CharacterSave::new_guest("새내기".into(), weapon);
    let mut party = Party::new(stage, vec![save], seed, None);
    party.bots[0].only_attacks = true;
    let (mut kills, mut deaths) = (0, Vec::new());
    while party.now < 600 * TICKS_PER_SEC {
        let bot = &party.bots[0];
        let level = bot.me.stats.level;
        // 초급 구역 안에서만 고른다.
        let nearest = bot.me.nearest(|_, m| stage.rules.kind(m.kind).zone == 1);
        let kind = nearest.map_or(1, |(id, _)| bot.me.monsters[&id].kind);
        party.hunt(stage.rules.kind(kind), 0.0);
        party.tick(|_, bot, msg| match *msg {
            ServerMsg::Reward { .. } => kills += 1,
            ServerMsg::Death { id } if id == bot.me.id => deaths.push((level, bot.hurt_by)),
            _ => {}
        });
    }
    Newcomer {
        kills,
        level: party.bots[0].me.stats.level,
        deaths,
    }
}

impl fmt::Display for Newcomer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}마리, {}레벨", self.kills, self.level)?;
        for (mine, killer) in &self.deaths {
            write!(f, ", {mine}레벨일 때 {killer}레벨에게 죽음")?;
        }
        Ok(())
    }
}

/// 같은 레벨의 사람이 `kind`가 사는 곳에서 한 무리를 잡는다. 이기면 남은 체력의 비율.
pub fn duel(stage: &Stage, weapon: u8, kind: &Kind, seed: u64) -> Option<f64> {
    let mut save = usual(&stage.rules, weapon, kind.level);
    save.pos = Some(home_of(stage, kind));
    let mut party = Party::new(stage, vec![save], seed, None);
    let mut left = kind.group;
    while party.now < 120 * TICKS_PER_SEC && !party.bots[0].me.dead && left > 0 {
        party.hunt(kind, 0.0);
        // 물약 없이 어디까지 되는지 본다.
        let is_potion =
            |msg: &protocol::ClientMsg| matches!(msg, protocol::ClientMsg::UsePotion { .. });
        party.bots[0].out.retain(|msg| !is_potion(msg));
        party
            .tick(|_, _, msg| left -= u32::from(matches!(msg, ServerMsg::Reward { .. })).min(left));
    }
    (left == 0).then(|| party.bots[0].hp_ratio())
}

/// `kind`가 사는 구역의 왼쪽.
pub fn home_of(stage: &Stage, kind: &Kind) -> Pos {
    let outer = [32, 60, 97][usize::from(kind.zone) - 1];
    stage.land.nearest_open(Pos::new(128 - outer, 120))
}
