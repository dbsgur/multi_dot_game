//! 1,000명이 걷고 말하고 사냥할 때 한 틱에 걸리는 시간.
//! `cargo run --release -p world --example tick_bench`

mod common;

use std::hint::black_box;
use std::time::{Duration, Instant};

use common::{MAP, Rules, Screen};
use protocol::{ClientMsg, ServerMsg, dir};
use world::{CharacterSave, Config, Map, Pos, World};

const PEOPLE: u16 = 1000;
const WARMUP: u32 = 100;
const TICKS: u32 = 3000;

fn main() {
    let map = std::fs::read(MAP).expect("shared/map.bin");
    println!("{PEOPLE}명, {TICKS}틱. 단위 ms\n");
    println!(
        "{:<34} {:>7} {:>7} {:>7} {:>10} {:>9} {:>9}",
        "", "p50", "p99", "max", "1인당 B/s", "틱당 타격", "최대 타격"
    );
    let town = |_| Pos::new(128, 120);
    let sector = |i: u16| Pos::new(114 + (i % 12) as u8, 114 + (i / 12 % 12) as u8);
    let everywhere = |i: u16| Pos::new(4 + (i % 32 * 7) as u8, 4 + (i / 32 * 7) as u8);
    // 마을과 맞닿은 초급 구역. 몬스터가 가장 빽빽하다.
    let beginner = |i: u16| Pos::new(93 + (i % 4) as u8, 120 + (i / 4 % 4) as u8);
    // 먼저 공격하는 몬스터가 사방에서 몰려온다.
    let advanced = |i: u16| Pos::new(20 + (i % 8) as u8, 120 + (i / 8 % 8) as u8);
    let toads = |i: u16| Pos::new(76 + (i % 4) as u8, 100 + (i / 4 % 4) as u8);

    run("같은 칸에 몰려 걷기", &map, walk, 30, town);
    run("한 구역(16×16)에 흩어져 걷기", &map, walk, 30, sector);
    run("맵 전체에 흩어져 걷기", &map, walk, 30, everywhere);
    run("맵 전체에 흩어져 사냥", &map, hunt, 30, everywhere);
    run("한곳에 몰려 초급 구역 사냥", &map, hunt, 30, beginner);
    run("한곳에 몰려 고급 구역 사냥", &map, hunt, 30, advanced);
    run("한 무리로 고급 구역 휩쓸기", &map, sweep, 30, advanced);
    // 약할수록 여러 번 때려야 해서 알릴 것이 가장 많다.
    run("1레벨 무리로 두꺼비 휩쓸기", &map, sweep, 1, toads);
    run("1레벨 무리로 고급 구역 휩쓸기", &map, sweep, 1, advanced);
}

/// 봇 하나가 이번 틱에 보낼 것.
type Play = fn(&Bot, u32, &Rules, &mut Vec<ClientMsg>);

struct Bot {
    index: u32,
    job: u8,
    screen: Screen,
}

fn run(label: &str, map: &[u8], play: Play, level: u8, place: impl Fn(u16) -> Pos) {
    let config = Config {
        max_players: PEOPLE,
        seed: 1,
    };
    let rules = Rules::load();
    let mut world = World::new(config, Map::load(map).expect("valid map"));
    let mut bots: Vec<Bot> = (0..PEOPLE)
        .map(|i| {
            let job = (i % 2) as u8;
            let id = world
                .join(CharacterSave {
                    level,
                    pos: Some(place(i)),
                    ..CharacterSave::new_guest(format!("봇{i}"), job)
                })
                .expect("not full");
            Bot {
                index: u32::from(i),
                job,
                screen: Screen::new(id),
            }
        })
        .collect();

    let mut times = Vec::new();
    let (mut bytes, mut hits, mut most_hits) = (0, 0, 0);
    let mut msgs = Vec::new();
    let mut frames: Vec<Option<Vec<u8>>> = Vec::new();
    for tick in 0..WARMUP + TICKS {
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
        world.tick(|_, output| frames.push(black_box(output.single_frame())));
        let took = started.elapsed();

        let mut hits_now = 0;
        // 프레임은 자리 순서로 오고, 아무도 나가지 않으므로 들어온 순서와 같다.
        for (bot, frame) in bots.iter_mut().zip(&frames) {
            let Some(frame) = frame else {
                continue;
            };
            let msgs = bot.screen.read(frame);
            if tick >= WARMUP {
                bytes += frame.len();
                let mine = |msg: &&ServerMsg| matches!(msg, ServerMsg::Hit { src, .. } if *src == bot.screen.id);
                hits_now += msgs.iter().filter(mine).count();
            }
        }
        if tick >= WARMUP {
            times.push(took);
            hits += hits_now;
            most_hits = most_hits.max(hits_now);
        }
    }
    times.sort_unstable();
    let at = |q: f64| ms(times[((times.len() - 1) as f64 * q) as usize]);
    println!(
        "{label:<34} {:>7.3} {:>7.3} {:>7.3} {:>10} {:>9.1} {most_hits:>9}",
        at(0.5),
        at(0.99),
        at(1.0),
        bytes / usize::from(PEOPLE) / (TICKS as usize / 10),
        hits as f64 / f64::from(TICKS)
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

fn hunt(bot: &Bot, tick: u32, rules: &Rules, out: &mut Vec<ClientMsg>) {
    walk(bot, tick, rules, out);
    strike(bot, tick, rules, out);
}

/// 사거리 안의 가장 가까운 몬스터에게 쓸 수 있는 것을 모두 쓴다.
fn strike(bot: &Bot, tick: u32, rules: &Rules, out: &mut Vec<ClientMsg>) {
    let job = &rules.jobs[usize::from(bot.job)];
    let Some((target, distance)) = bot.screen.nearest(|_, _| true) else {
        return;
    };
    if distance > job.range {
        return;
    }
    if (tick + bot.index).is_multiple_of(job.attack_ticks) {
        out.push(ClientMsg::Attack { target });
    }
    for skill in rules.skills.iter().filter(|skill| skill.job == bot.job) {
        if (tick + bot.index).is_multiple_of(skill.cooldown_ms / 100) {
            let slot = skill.slot;
            out.push(ClientMsg::Skill { slot, target });
        }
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
