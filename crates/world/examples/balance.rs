//! 장비 없이 혼자 사냥하는 봇이 30레벨까지 가는 데 걸리는 시간을 직업마다 잰다.
//! `cargo run --release -p world --example balance [씨앗 수]`
//!
//! 봇은 게임을 조금 해 본 사람 정도로 움직인다. 자기 레벨에 어울리는 몬스터 가운데 경험치를
//! 가장 빨리 주는 상대를 찾아가고, 다음 싸움을 버틸 만큼 쉬고, 스킬은 쓸 수 있을 때마다 쓴다.
//! 죽으면 레벨이 오를 때까지 그 몬스터를 피한다. 물러나며 쏘는 재주는 부리지 않는다.

mod common;

use std::collections::VecDeque;

use common::{Job, Kind, MAP, Rules, Screen, Stats};
use protocol::{ClientMsg, ServerMsg, dir, reject};
use world::{CharacterSave, Config, MAP_SIZE, Map, Pos, TICKS_PER_SEC, World, Zone, zone_at};

const TICKS_PER_HOUR: u32 = 3600 * TICKS_PER_SEC;
/// 이 시간이 지나도 30레벨이 못 되면 그만둔다.
const GIVE_UP: u32 = 30 * TICKS_PER_HOUR;
const BANDS: [(u8, u8); 6] = [(1, 5), (6, 10), (11, 15), (16, 20), (21, 25), (26, 29)];
/// 걷는 데 걸리는 틱 수.
const STEP_TICKS: u32 = 3;
/// 자기보다 이만큼 넘게 약한 몬스터는 잡지 않는다.
const LEVEL_GAP: u8 = 8;

fn main() {
    let seeds: u64 = std::env::args().nth(1).map_or(3, |n| n.parse().unwrap());
    let tiles = std::fs::read(MAP).expect("shared/map.bin");
    let rules = Rules::load();
    println!("구간마다: 분당 처치 / 걸린 시간(분) / 죽은 횟수 / 주로 잡은 몬스터\n");
    std::thread::scope(|scope| {
        let runs: Vec<_> = rules
            .jobs
            .iter()
            .flat_map(|job| (1..=seeds).map(move |seed| (job, seed)))
            .map(|(job, seed)| {
                let (rules, tiles) = (&rules, &tiles);
                scope.spawn(move || (job, seed, Hunter::new(rules, job, tiles, seed).play()))
            })
            .collect();
        for run in runs {
            let (job, seed, record) = run.join().unwrap();
            record.print(&job.name, seed, &rules);
        }
    });
    println!("\n초급 구역에서 공격만 누르고 있는 1레벨 (10분)");
    for job in &rules.jobs {
        for seed in 1..=seeds {
            println!("    {}", newcomer(&rules, job, &tiles, seed));
        }
    }
    println!("\n자기 레벨에 맞는 몬스터와 가득 찬 체력으로 한 번 싸웠을 때 (이긴 비율, 남은 체력)");
    for job in &rules.jobs {
        duels(&rules, job, &tiles);
    }
}

/// 레벨 구간별 기록.
#[derive(Default)]
struct Record {
    ticks: [u32; BANDS.len()],
    kills: [u32; BANDS.len()],
    deaths: [u32; BANDS.len()],
    by_kind: [[u32; 16]; BANDS.len()],
    finished: bool,
}

impl Record {
    fn print(&self, job: &str, seed: u64, rules: &Rules) {
        let hours = f64::from(self.ticks.iter().sum::<u32>()) / f64::from(TICKS_PER_HOUR);
        let kills: u32 = self.kills.iter().sum();
        println!(
            "{job} #{seed}: {}{hours:.1}시간, {kills}마리(분당 {:.1}), {}번 죽음",
            if self.finished {
                "30레벨까지 "
            } else {
                "포기 "
            },
            f64::from(kills) / hours / 60.0,
            self.deaths.iter().sum::<u32>()
        );
        for (band, (from, to)) in BANDS.iter().enumerate() {
            let minutes = f64::from(self.ticks[band]) / f64::from(60 * TICKS_PER_SEC);
            let favorite = (0..16)
                .max_by_key(|&kind| self.by_kind[band][kind])
                .unwrap();
            let name = match self.by_kind[band][favorite] {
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

struct Hunter<'a> {
    rules: &'a Rules,
    job: &'a Job,
    world: World,
    land: Land,
    me: Screen,
    now: u32,
    seq: u16,
    step_at: u32,
    attack_at: u32,
    skill_at: [u32; 3],
    /// 지금 가고 있는 길. 다음에 갈 방향이 맨 앞에 있다.
    path: VecDeque<u8>,
    resting: bool,
    /// 때릴 수 없다고 거절당한 몬스터와, 다시 노려도 되는 때.
    avoid: Option<(u16, u32)>,
    engaged: Option<u16>,
    /// 나를 때린 마지막 몬스터의 레벨.
    hurt_by: u8,
    /// 죽었을 때의 내 레벨과 나를 죽인 몬스터의 레벨.
    fear: Option<(u8, u8)>,
    rolls: u64,
}

impl<'a> Hunter<'a> {
    fn new(rules: &'a Rules, job: &'a Job, tiles: &[u8], seed: u64) -> Self {
        let config = Config {
            max_players: 1,
            seed,
        };
        let map = Map::load(tiles).expect("valid map");
        let land = Land::new(&map);
        let mut world = World::new(config, map);
        let id = world
            .join(CharacterSave::new_guest("사냥꾼".into(), job.id))
            .expect("empty world");
        Self {
            rules,
            job,
            world,
            land,
            me: Screen::new(id),
            now: 0,
            seq: 0,
            step_at: 0,
            attack_at: 0,
            skill_at: [0; 3],
            path: VecDeque::new(),
            resting: false,
            avoid: None,
            engaged: None,
            hurt_by: 0,
            fear: None,
            rolls: seed,
        }
    }

    fn play(mut self) -> Record {
        let mut record = Record::default();
        self.tick();
        while self.now < GIVE_UP {
            let level = self.me.stats.level;
            let Some(band) = BANDS.iter().position(|&(_, to)| level <= to) else {
                record.finished = true;
                break;
            };
            if !self.me.dead {
                self.act();
            }
            let target = self.engaged.and_then(|id| self.me.monsters.get(&id));
            let kind = target.map(|monster| usize::from(monster.kind));
            for msg in self.tick() {
                match msg {
                    ServerMsg::Reward { .. } => {
                        record.kills[band] += 1;
                        record.by_kind[band][kind.unwrap_or(0)] += 1;
                    }
                    ServerMsg::Death { id } if id == self.me.id => record.deaths[band] += 1,
                    _ => {}
                }
            }
            record.ticks[band] += 1;
        }
        record
    }

    fn tick(&mut self) -> Vec<ServerMsg> {
        let mut msgs = Vec::new();
        let me = &mut self.me;
        self.world.tick(|_, output| {
            if let Some(frame) = output.single_frame() {
                msgs = me.read(&frame);
            }
        });
        self.now += 1;
        for msg in &msgs {
            match *msg {
                ServerMsg::Cooldown { slot, ms } => {
                    self.skill_at[usize::from(slot)] = self.now + ms / 100;
                }
                ServerMsg::StepAck { ok: false, .. } | ServerMsg::Teleport { .. } => {
                    self.path.clear();
                }
                ServerMsg::Reject {
                    code: reject::NOT_FOUND,
                } => self.avoid = self.engaged.map(|id| (id, self.now + 50)),
                ServerMsg::Hit { src, dst, .. } if dst == self.me.id => {
                    if let Some(monster) = self.me.monsters.get(&src) {
                        self.hurt_by = self.rules.kind(monster.kind).level;
                    }
                }
                ServerMsg::Death { id } if id == self.me.id => {
                    self.fear = Some((self.me.stats.level, self.hurt_by));
                }
                _ => {}
            }
        }
        msgs
    }

    fn act(&mut self) {
        let Stats { hp, max_hp, .. } = self.me.stats;
        let prey = self.best_prey();
        // 나에게 붙은 몬스터가 있으면 먼저 그쪽을 처리한다.
        let threat = self.engaged.filter(|id| {
            let monster = self.me.monsters.get(id);
            monster.is_some_and(|m| m.hp_pct < 100 && m.at.distance(self.me.at) <= 8)
        });
        let attacker = self
            .me
            .nearest(|_, m| m.at.distance(self.me.at) <= 1 && self.is_aggressive(m.kind));
        let threat = threat.or(attacker.map(|(id, _)| id));
        if let Some(target) = threat.filter(|&id| !self.is_avoided(id)) {
            self.resting = false;
            return self.fight(target);
        }

        let toll = self.cost_of(prey).toll;
        if self.resting || f64::from(hp) < (toll * 1.4).min(0.9 * f64::from(max_hp)) {
            self.resting = f64::from(hp) < f64::from(max_hp) * 0.95;
            if self.resting {
                return self.rest();
            }
        }

        let worth = |kind: &Kind| {
            let fitting = kind.level + LEVEL_GAP >= self.me.stats.level;
            kind.id == prey.id || (fitting && kind.level < prey.level)
        };
        let target = self.me.nearest(|id, m| {
            worth(self.rules.kind(m.kind)) && m.hp_pct == 100 && !self.is_avoided(id)
        });
        match target {
            Some((id, _)) => self.fight(id),
            None => {
                self.engaged = None;
                self.roam(prey);
            }
        }
    }

    fn is_aggressive(&self, kind: u8) -> bool {
        self.rules.kind(kind).aggro_range > 0
    }

    fn is_avoided(&self, id: u16) -> bool {
        self.avoid
            .is_some_and(|(avoided, until)| avoided == id && self.now < until)
    }

    /// 다가가서 때린다.
    fn fight(&mut self, target: u16) {
        self.engaged = Some(target);
        let at = self.me.monsters[&target].at;
        let distance = at.distance(self.me.at);
        if distance <= self.job.range && zone_at(self.me.at) != Zone::Town {
            self.path.clear();
            let hurt = self.me.stats.hp < self.me.stats.max_hp / 2;
            let crowd = |radius: u8, center: Pos| {
                let near = self.me.monsters.values();
                near.filter(|m| m.at.distance(center) <= radius).count()
            };
            let wanted = match self.job.id {
                0 => [true, crowd(1, self.me.at) >= 2, hurt],
                _ => [true, crowd(2, at) >= 2 || distance <= 2, hurt],
            };
            // 급한 스킬이 뒤쪽 칸에 있다.
            for slot in (0..3).rev() {
                if wanted[slot] && self.can_cast(slot) {
                    self.skill_at[slot] = self.now + TICKS_PER_SEC;
                    self.attack_at = self.attack_at.max(self.now + 5);
                    let slot = slot as u8;
                    return self
                        .world
                        .handle(self.me.id, ClientMsg::Skill { slot, target });
                }
            }
            if self.now >= self.attack_at {
                self.attack_at = self.now + self.job.attack_ticks;
                self.world.handle(self.me.id, ClientMsg::Attack { target });
            }
            return;
        }
        if self.now >= self.step_at {
            let reach = self.job.range;
            let in_reach = |pos: Pos| pos.distance(at) <= reach && zone_at(pos) != Zone::Town;
            self.path = self.land.path(self.me.at, in_reach);
            self.walk();
        }
    }

    fn skills(&self) -> impl Iterator<Item = &'a common::Skill> {
        let job = self.job.id;
        let level = self.me.stats.level;
        let own = self.rules.skills.iter();
        own.filter(move |skill| skill.job == job && skill.level <= level)
    }

    fn can_cast(&self, slot: usize) -> bool {
        self.now >= self.skill_at[slot]
            && self
                .skills()
                .any(|skill| usize::from(skill.slot) == slot && skill.mp <= self.me.stats.mp)
    }

    /// 먼저 공격하는 몬스터에게서 떨어져 쉰다.
    fn rest(&mut self) {
        self.engaged = None;
        let danger = self.me.nearest(|_, m| self.is_aggressive(m.kind));
        let Some((id, distance)) = danger else {
            return;
        };
        if distance > 10 || self.now < self.step_at {
            return;
        }
        if self.path.is_empty() {
            let threat = self.me.monsters[&id].at;
            let safe = |pos: Pos| pos.distance(threat) > 12 && depth(pos) <= depth(self.me.at);
            self.path = self.land.path(self.me.at, safe);
            self.path.truncate(4);
        }
        self.walk();
    }

    /// `prey`가 사는 구역의 아무 데나 찾아간다.
    fn roam(&mut self, prey: &Kind) {
        if self.now < self.step_at {
            return;
        }
        if self.path.is_empty() {
            let peers: Vec<&Kind> = self
                .rules
                .monsters
                .iter()
                .filter(|kind| kind.zone == prey.zone)
                .collect();
            let rank = peers.iter().position(|kind| kind.id == prey.id).unwrap();
            let (inner, outer) = [(24, 55), (55, 92), (92, 127)][usize::from(prey.zone) - 1];
            let width = (outer - inner) / peers.len();
            let goal = loop {
                let pos = Pos::new(self.roll(MAP_SIZE) as u8, self.roll(MAP_SIZE) as u8);
                let ring = inner + rank * width + 1..=inner + (rank + 1) * width;
                if ring.contains(&depth(pos)) && pos.distance(self.me.at) < 60 {
                    break pos;
                }
                // 너무 멀면 가까운 쪽으로 한 걸음씩.
                if !ring.contains(&depth(self.me.at)) && self.roll(200) == 0 {
                    break pos;
                }
            };
            self.path = self.land.path(self.me.at, |pos| pos.distance(goal) <= 1);
        }
        self.walk();
    }

    fn walk(&mut self) {
        let Some(dir) = self.path.pop_front() else {
            return;
        };
        self.seq = self.seq.wrapping_add(1);
        self.step_at = self.now + STEP_TICKS;
        let seq = self.seq;
        self.world.handle(self.me.id, ClientMsg::Step { seq, dir });
    }

    /// 쉬는 시간까지 더해 경험치를 가장 빨리 주는 상대. 체력을 너무 많이 잃는 상대와,
    /// 레벨이 너무 낮은 상대는 피한다.
    fn best_prey(&self) -> &'a Kind {
        let Stats { level, max_hp, .. } = self.me.stats;
        let feared = |kind: &Kind| {
            self.fear
                .is_some_and(|(at, killer)| at == level && kind.level >= killer)
        };
        let affordable = || {
            let all = self.rules.monsters.iter();
            all.filter(|&kind| self.cost_of(kind).toll <= 0.6 * f64::from(max_hp) && !feared(kind))
        };
        let gain =
            |kind: &Kind| f64::from(5 + 3 * u16::from(kind.level)) / self.cost_of(kind).seconds;
        affordable()
            .filter(|kind| kind.level + LEVEL_GAP >= level)
            .max_by(|a, b| gain(a).total_cmp(&gain(b)))
            .or(affordable().next_back())
            .unwrap_or(&self.rules.monsters[0])
    }

    /// 한 마리를 잡는 데 드는 것의 어림.
    fn cost_of(&self, kind: &Kind) -> Cost {
        let Stats {
            atk, def, max_hp, ..
        } = self.me.stats;
        let blow = |power: f64| (f64::from(atk) * power - f64::from(kind.def)).max(1.0);
        let every = f64::from(self.job.attack_ticks) / 10.0;
        // 스킬 하나를 쓰면 기본 공격이 0.5초 밀린다.
        let first = self.skills().next().expect("everyone has a first skill");
        let period = f64::from(first.cooldown_ms) / 1000.0;
        let per_second = (blow(1.0) * (period - 0.5) / every + blow(first.power)) / period;
        let fight = f64::from(kind.hp) / per_second;
        // 멀리서 쏘는 직업은 다가오는 동안 맞지 않는다.
        let exposed = (fight - if self.job.range > 1 { 2.0 } else { 0.0 }).max(0.0);
        // 무리는 한 마리씩 줄이는 동안 나머지에게도 맞는다.
        let together = f64::from(kind.group + 1) / 2.0;
        let hits = together * exposed * 10.0 / f64::from(kind.attack_ticks);
        let toll = hits * f64::from(kind.atk.saturating_sub(def).max(1));
        Cost {
            toll,
            seconds: fight + 4.0 + toll / (0.02 * f64::from(max_hp)),
        }
    }

    fn roll(&mut self, n: usize) -> usize {
        self.rolls = self
            .rolls
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.rolls >> 33) as usize % n
    }
}

struct Cost {
    /// 잃는 체력.
    toll: f64,
    seconds: f64,
}

/// 맵 한가운데에서 떨어진 정도.
fn depth(pos: Pos) -> usize {
    let off = |at: u8| (2 * usize::from(at)).abs_diff(MAP_SIZE - 1) / 2;
    off(pos.x).max(off(pos.y))
}

/// 봇이 외운 지형.
struct Land {
    open: Vec<bool>,
}

impl Land {
    fn new(map: &Map) -> Self {
        let all = (0..MAP_SIZE * MAP_SIZE)
            .map(|i| map.is_walkable(Pos::new((i % MAP_SIZE) as u8, (i / MAP_SIZE) as u8)));
        Self {
            open: all.collect(),
        }
    }

    /// `done`인 칸까지 가장 짧은 길의 방향들.
    fn path(&self, from: Pos, done: impl Fn(Pos) -> bool) -> VecDeque<u8> {
        let index = |pos: Pos| usize::from(pos.y) * MAP_SIZE + usize::from(pos.x);
        let mut came: Vec<Option<(Pos, u8)>> = vec![None; self.open.len()];
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            if done(at) {
                let mut path = VecDeque::new();
                let mut back = at;
                while back != from {
                    let (previous, dir) = came[index(back)].expect("visited");
                    path.push_front(dir);
                    back = previous;
                }
                return path;
            }
            let Pos { x, y } = at;
            for (to, dir) in [
                (x.checked_add(1).map(|x| Pos::new(x, y)), dir::RIGHT),
                (x.checked_sub(1).map(|x| Pos::new(x, y)), dir::LEFT),
                (y.checked_add(1).map(|y| Pos::new(x, y)), dir::DOWN),
                (y.checked_sub(1).map(|y| Pos::new(x, y)), dir::UP),
            ] {
                if let Some(to) = to.filter(|&to| to != from && self.open[index(to)])
                    && came[index(to)].is_none()
                {
                    came[index(to)] = Some((at, dir));
                    queue.push_back(to);
                }
            }
        }
        VecDeque::new()
    }
}

/// 초급 구역에서 쉬지도 스킬을 쓰지도 않고 가장 가까운 몬스터만 때린다.
fn newcomer(rules: &Rules, job: &Job, tiles: &[u8], seed: u64) -> String {
    let mut hunter = Hunter::new(rules, job, tiles, seed);
    hunter.skill_at = [u32::MAX; 3];
    hunter.tick();
    let mut kills = 0;
    let mut killers = Vec::new();
    while hunter.now < 600 * TICKS_PER_SEC {
        if !hunter.me.dead {
            let busy = hunter
                .engaged
                .filter(|id| hunter.me.monsters.contains_key(id));
            let target = busy.or(hunter.me.nearest(|_, _| true).map(|(id, _)| id));
            match target {
                Some(id) => hunter.fight(id),
                None => hunter.roam(&rules.monsters[0]),
            }
        }
        for msg in hunter.tick() {
            match msg {
                ServerMsg::Reward { .. } => kills += 1,
                ServerMsg::Death { id } if id == hunter.me.id => {
                    killers.push((hunter.me.stats.level, hunter.hurt_by));
                }
                _ => {}
            }
        }
    }
    let level = hunter.me.stats.level;
    let deaths: Vec<String> = killers
        .iter()
        .map(|(mine, monster)| format!("{mine}레벨이 {monster}레벨에게"))
        .collect();
    let deaths = match deaths.is_empty() {
        true => "죽지 않음".to_owned(),
        false => format!("{}번 죽음({})", deaths.len(), deaths.join(", ")),
    };
    format!("{}: {kills}마리, {level}레벨이 됨, {deaths}", job.name)
}

/// 종류마다, 같은 레벨의 사람이 자기 구역에서 가장 가까운 한 마리에게 덤벼 본다.
fn duels(rules: &Rules, job: &Job, tiles: &[u8]) {
    const ROUNDS: u32 = 20;
    print!("    {}:", job.name);
    for kind in &rules.monsters {
        let (mut wins, mut left) = (0, 0.0);
        for seed in 0..ROUNDS {
            let mut hunter = Hunter::new(rules, job, tiles, u64::from(seed) + 1);
            hunter.world.leave(hunter.me.id);
            let outer = [32, 60, 97][usize::from(kind.zone) - 1] as u8;
            let save = CharacterSave {
                level: kind.level,
                pos: Some(hunter.land.nearest_open(Pos::new(128 - outer, 120))),
                ..CharacterSave::new_guest("도전자".into(), job.id)
            };
            hunter.me = Screen::new(hunter.world.join(save).expect("empty world"));
            hunter.tick();
            let deadline = 120 * TICKS_PER_SEC;
            while hunter.now < deadline && !hunter.me.dead {
                let target = hunter
                    .engaged
                    .filter(|id| hunter.me.monsters.contains_key(id));
                let target = target.or(hunter
                    .me
                    .nearest(|_, m| m.kind == kind.id)
                    .map(|(id, _)| id));
                match target {
                    Some(id) => hunter.fight(id),
                    None => hunter.roam(kind),
                }
                if hunter
                    .tick()
                    .iter()
                    .any(|msg| matches!(msg, ServerMsg::Reward { .. }))
                {
                    wins += 1;
                    left += f64::from(hunter.me.stats.hp) / f64::from(hunter.me.stats.max_hp);
                    break;
                }
            }
        }
        let left = 100.0 * left / f64::from(wins.max(1));
        print!(" {} {}%({left:.0}%)", kind.name, wins * 100 / ROUNDS);
    }
    println!();
}

impl Land {
    fn nearest_open(&self, near: Pos) -> Pos {
        let index = |pos: Pos| usize::from(pos.y) * MAP_SIZE + usize::from(pos.x);
        let all =
            (0..self.open.len()).map(|i| Pos::new((i % MAP_SIZE) as u8, (i / MAP_SIZE) as u8));
        all.filter(|&pos| self.open[index(pos)])
            .min_by_key(|pos| pos.distance(near))
            .expect("map has open tiles")
    }
}
