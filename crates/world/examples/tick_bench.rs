//! 1,000명이 걷고 말하고 사냥하고 보스와 싸울 때 한 틱에 걸리는 시간.
//! `cargo run --release -p world --example tick_bench`

mod common;

use std::collections::HashMap;
use std::hint::black_box;
use std::time::{Duration, Instant};

use common::rules::{Rules, Target};
use common::{MAP, Screen};
use protocol::{ClientMsg, ServerMsg, dir};
use world::{CharacterSave, Config, Focus, Map, Pos, WEAPON_KINDS, World};

const PEOPLE: u16 = 1000;
const WARMUP: u32 = 100;
const TICKS: u32 = 3000;
/// 보스와 싸우는 사람 수. 나머지는 흩어져 사냥한다.
const RAIDERS: u16 = 200;
/// 전념을 세 번 쌓은 레벨. 스킬 여덟 개를 모두 쓴다.
const VETERAN: u8 = 30;

fn main() {
    let map = std::fs::read(MAP).expect("shared/map.bin");
    println!("{PEOPLE}명, {TICKS}틱. 단위 ms\n");
    println!(
        "{:<34} {:>7} {:>7} {:>7} {:>10} {:>9} {:>9} {:>9} {:>10}",
        "", "p50", "p99", "max", "1인당 B/s", "틱당 스킬", "틱당 타격", "최대 타격", "모두 나가기"
    );
    let town = |_| Pos::new(128, 120);
    let sector = |i: u16| Pos::new(114 + (i % 12) as u8, 114 + (i / 12 % 12) as u8);
    let everywhere = |i: u16| Pos::new(4 + (i % 32 * 7) as u8, 4 + (i / 32 * 7) as u8);
    // 마을과 맞닿은 초급 구역. 몬스터가 가장 빽빽하다.
    let beginner = |i: u16| Pos::new(93 + (i % 4) as u8, 120 + (i / 4 % 4) as u8);
    // 먼저 공격하는 몬스터가 사방에서 몰려온다.
    let advanced = |i: u16| Pos::new(20 + (i % 8) as u8, 120 + (i / 8 % 8) as u8);
    let raid = |i: u16| match i {
        0..RAIDERS => Pos::new(220 + (i % 16) as u8, 228 + (i / 16 % 16) as u8),
        _ => everywhere(i),
    };
    let all_raid = |i: u16| Pos::new(212 + (i % 32) as u8, 221 + (i / 32) as u8);
    let toads = |i: u16| Pos::new(76 + (i % 4) as u8, 100 + (i / 4 % 4) as u8);

    run("같은 칸에 몰려 걷기", &map, walk, VETERAN, town);
    run("한 구역(16×16)에 흩어져 걷기", &map, walk, VETERAN, sector);
    run("맵 전체에 흩어져 걷기", &map, walk, VETERAN, everywhere);
    // 한 번 쓸 때마다 1,000명 모두에게 효과가 걸린다.
    run("같은 칸에 몰려 서로 버프", &map, cheer, VETERAN, town);
    run("맵 전체에 흩어져 사냥", &map, hunt, VETERAN, everywhere);
    run("한곳에 몰려 초급 구역 사냥", &map, hunt, VETERAN, beginner);
    run("한곳에 몰려 고급 구역 사냥", &map, hunt, VETERAN, advanced);
    run(
        "맵 전체에 흩어져 모두 스킬",
        &map,
        all_out,
        VETERAN,
        everywhere,
    );
    run("한곳에 몰려 모두 스킬", &map, all_out, VETERAN, advanced);
    run(
        "보스에 200명, 나머지는 스킬 사냥",
        &map,
        all_out,
        VETERAN,
        raid,
    );
    run("보스에 모두", &map, all_out, VETERAN, all_raid);
    run("한 무리로 고급 구역 휩쓸기", &map, sweep, VETERAN, advanced);
    // 약할수록 여러 번 때려야 해서 알릴 것이 가장 많다.
    run("1레벨 무리로 두꺼비 휩쓸기", &map, sweep, 1, toads);
    run("1레벨 무리로 고급 구역 휩쓸기", &map, sweep, 1, advanced);
}

/// 봇 하나가 이번 틱에 보낼 것.
type Play = fn(&Bot, u32, &Rules, &mut Vec<ClientMsg>);

struct Bot {
    index: u32,
    weapon: u8,
    screen: Screen,
}

fn run(label: &str, map: &[u8], play: Play, level: u8, place: impl Fn(u16) -> Pos) {
    let config = Config {
        max_players: PEOPLE,
        seed: 1,
        boss_first_ticks: Some(WARMUP / 2),
    };
    let rules = Rules::load();
    let mut world = World::new(config, Map::load(map).expect("valid map"));
    let enter = |world: &mut World, i: u16| {
        let weapon = (i % u16::from(WEAPON_KINDS)) as u8 + 1;
        let mut focus = Focus::default();
        focus.counts[usize::from(weapon) - 1] = level / 10;
        let save = CharacterSave {
            level,
            pos: Some(place(i)),
            hp_potion: 99,
            mp_potion: 99,
            focus,
            ..CharacterSave::new_guest(format!("봇{i}"), weapon)
        };
        Bot {
            index: u32::from(i),
            weapon,
            screen: Screen::new(world.join(save).expect("not full")),
        }
    };
    let mut bots: Vec<Bot> = (0..PEOPLE).map(|i| enter(&mut world, i)).collect();

    let mut times = Vec::new();
    let (mut bytes, mut casts, mut hits, mut most_hits) = (0, 0, 0, 0);
    let mut msgs = Vec::new();
    let mut frames: HashMap<u16, Option<Vec<u8>>> = HashMap::new();
    for tick in 0..WARMUP + TICKS {
        // 쓰러진 사람은 싸우던 자리로 다시 데려와 사람 수를 지킨다.
        for (i, bot) in (0..).zip(&mut bots) {
            if bot.screen.dead {
                world.leave(bot.screen.id);
                *bot = enter(&mut world, i);
            }
        }
        let mut requests = Vec::new();
        for bot in &bots {
            play(bot, tick, &rules, &mut msgs);
            requests.extend(msgs.drain(..).map(|msg| (bot.screen.id, msg)));
        }

        // 서버가 하는 일만 잰다. 봇의 판단과 해석은 빼야 한다.
        let started = Instant::now();
        for (id, msg) in requests {
            world.handle(id, msg);
        }
        frames.clear();
        world.tick(|id, output| drop(frames.insert(id, black_box(output.single_frame()))));
        let took = started.elapsed();

        let mut hits_now = 0;
        for bot in &mut bots {
            let Some(Some(frame)) = frames.get(&bot.screen.id) else {
                continue;
            };
            let msgs = bot.screen.read(frame);
            if tick >= WARMUP {
                bytes += frame.len();
                for msg in msgs {
                    match msg {
                        ServerMsg::Hit { src, .. } if src == bot.screen.id => hits_now += 1,
                        ServerMsg::SkillFx { src, .. } if src == bot.screen.id => casts += 1,
                        _ => {}
                    }
                }
            }
        }
        if tick >= WARMUP {
            times.push(took);
            hits += hits_now;
            most_hits = most_hits.max(hits_now);
        }
    }
    // 서버를 끄거나 회선이 끊기면 한 틱에 모두 나간다.
    let started = Instant::now();
    for bot in &bots {
        world.leave(bot.screen.id);
    }
    let left = ms(started.elapsed());
    times.sort_unstable();
    let at = |q: f64| ms(times[((times.len() - 1) as f64 * q) as usize]);
    println!(
        "{label:<34} {:>7.3} {:>7.3} {:>7.3} {:>10} {:>9.1} {:>9.1} {most_hits:>9} {left:>10.3}",
        at(0.5),
        at(0.99),
        at(1.0),
        bytes / usize::from(PEOPLE) / (TICKS as usize / 10),
        f64::from(casts) / f64::from(TICKS),
        f64::from(hits) / f64::from(TICKS)
    );
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// 앞뒤로 오가며 걷고 가끔 말한다. 처음 자리 근처에 머문다.
fn walk(bot: &Bot, tick: u32, _: &Rules, out: &mut Vec<ClientMsg>) {
    let i = bot.index;
    if (tick + i).is_multiple_of(3) {
        let turn = (tick / 3 + i) % 4;
        let dir = [dir::RIGHT, dir::DOWN, dir::LEFT, dir::UP][turn as usize];
        let seq = (tick / 3) as u16;
        out.push(ClientMsg::Step { seq, dir });
    }
    if (tick + i * 7).is_multiple_of(100) {
        let text = "같이 사냥하실 분".to_owned();
        out.push(ClientMsg::Chat { text });
    }
}

/// 걸으면서 때리지 않는 스킬을 쓸 수 있을 때마다 쓴다.
fn cheer(bot: &Bot, tick: u32, rules: &Rules, out: &mut Vec<ClientMsg>) {
    walk(bot, tick, rules, out);
    let own = rules.open_skills(bot.weapon, VETERAN, 3);
    for skill in own.filter(|skill| skill.power == 0.0) {
        if (tick + bot.index).is_multiple_of(skill.cooldown_ms / 100) {
            let (skill, target) = (skill.id, bot.screen.id);
            out.push(ClientMsg::Skill { skill, target });
        }
    }
}

fn hunt(bot: &Bot, tick: u32, rules: &Rules, out: &mut Vec<ClientMsg>) {
    walk(bot, tick, rules, out);
    strike(bot, tick, rules, out);
}

/// 사거리 안의 가장 가까운 몬스터에게 쓸 수 있는 것을 모두 쓴다.
fn strike(bot: &Bot, tick: u32, rules: &Rules, out: &mut Vec<ClientMsg>) {
    let weapon = rules.weapon(bot.weapon);
    let Some((target, distance)) = bot.screen.nearest(|_, _| true) else {
        return;
    };
    if distance > weapon.range {
        return;
    }
    if (tick + bot.index).is_multiple_of(weapon.attack_ticks) {
        out.push(ClientMsg::Attack { target });
    }
    let level = bot.screen.stats.level;
    for skill in rules.open_skills(bot.weapon, level, level / 10) {
        if (tick + bot.index).is_multiple_of(skill.cooldown_ms / 100) {
            let skill = skill.id;
            out.push(ClientMsg::Skill { skill, target });
        }
    }
}

/// 보이는 보스, 없으면 가장 가까운 몬스터에게 달려가 여덟 스킬을 쓸 수 있을 때마다 쓴다.
fn all_out(bot: &Bot, tick: u32, rules: &Rules, out: &mut Vec<ClientMsg>) {
    let me = &bot.screen;
    let turn = tick + bot.index;
    if turn.is_multiple_of(80) {
        out.extend([0, 1].map(|kind| ClientMsg::UsePotion { kind }));
    }
    let boss = |id, _: &_| me.boss == Some(id);
    let aim = me.nearest(boss).or_else(|| me.nearest(|_, _| true));
    let weapon = rules.weapon(bot.weapon);
    let reached = aim.filter(|&(_, distance)| distance <= weapon.range);
    match (aim, reached) {
        (Some((target, _)), None) if turn.is_multiple_of(3) => {
            let dir = toward(me.at, me.monsters[&target].at, tick / 30);
            let seq = (tick / 3) as u16;
            out.push(ClientMsg::Step { seq, dir });
        }
        (_, Some((target, _))) if turn.is_multiple_of(weapon.attack_ticks) => {
            out.push(ClientMsg::Attack { target });
        }
        _ => {}
    }
    for skill in rules.open_skills(bot.weapon, VETERAN, 3) {
        // 스킬 사이에는 쉬는 때가 있어 한꺼번에 누르면 하나만 나간다.
        let apart = turn + u32::from(skill.order) * 6;
        let target = match skill.target {
            Target::Enemy => reached.map(|(target, _)| target),
            Target::Me | Target::Ally => Some(me.id),
        };
        if let Some(target) = target.filter(|_| apart.is_multiple_of(skill.cooldown_ms / 100)) {
            let skill = skill.id;
            out.push(ClientMsg::Skill { skill, target });
        }
    }
}

/// `to`에 가까워지는 쪽. 막혔을 때 돌아가도록 `phase`마다 먼저 갈 축을 바꾼다.
fn toward(from: Pos, to: Pos, phase: u32) -> u8 {
    let across = if to.x > from.x { dir::RIGHT } else { dir::LEFT };
    let along = if to.y > from.y { dir::DOWN } else { dir::UP };
    match (to.x == from.x, to.y == from.y) {
        (true, _) => along,
        (_, true) => across,
        _ if phase.is_multiple_of(2) => across,
        _ => along,
    }
}

/// 다 같이 위아래로 60칸씩 오가며 지나는 길의 몬스터를 쓸어 간다.
fn sweep(bot: &Bot, tick: u32, rules: &Rules, out: &mut Vec<ClientMsg>) {
    if tick.is_multiple_of(3) {
        let down = (tick / 3 / 60).is_multiple_of(2);
        let dir = if down { dir::DOWN } else { dir::UP };
        let seq = (tick / 3) as u16;
        out.push(ClientMsg::Step { seq, dir });
    }
    strike(bot, tick, rules, out);
}
