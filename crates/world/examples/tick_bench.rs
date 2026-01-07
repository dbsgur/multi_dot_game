//! 1,000명이 모두 걸을 때 한 틱에 걸리는 시간.
//! `cargo run --release -p world --example tick_bench`

use std::hint::black_box;
use std::time::Instant;

use protocol::{ClientMsg, dir};
use world::{CharacterSave, Config, Map, Pos, World};

const PEOPLE: u16 = 1000;
const WARMUP: u32 = 100;
const TICKS: u32 = 3000;

fn main() {
    let map = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin"))
        .expect("shared/map.bin");
    println!("{PEOPLE}명, {TICKS}틱. 단위 ms\n");
    println!(
        "{:<34} {:>7} {:>7} {:>7} {:>10}",
        "", "p50", "p99", "max", "1인당 B/s"
    );
    run("같은 칸에 몰려 있음", &map, |_| Pos::new(128, 120));
    run("한 구역(16×16)에 흩어짐", &map, |i| {
        Pos::new(114 + (i % 12) as u8, 114 + (i / 12 % 12) as u8)
    });
    run("맵 전체에 흩어짐", &map, |i| {
        Pos::new(4 + (i % 32 * 7) as u8, 4 + (i / 32 * 7) as u8)
    });
}

fn run(label: &str, map: &[u8], place: impl Fn(u16) -> Pos) {
    let config = Config {
        max_players: PEOPLE,
        seed: 1,
    };
    let mut world = World::new(config, Map::load(map).expect("valid map"));
    let ids: Vec<u16> = (0..PEOPLE)
        .map(|i| {
            let mut save = CharacterSave::new_guest(format!("봇{i}"), 0);
            save.pos = Some(place(i));
            world.join(save).expect("not full")
        })
        .collect();

    let mut times = Vec::new();
    let mut bytes = 0;
    for tick in 0..WARMUP + TICKS {
        let started = Instant::now();
        // 세 무리로 나뉘어 걷는다. 앞뒤로 오가므로 처음 자리 근처에 머문다.
        for (i, &id) in ids.iter().enumerate() {
            if (tick + i as u32).is_multiple_of(3) {
                let turn = (tick / 3 + i as u32) % 4;
                let dir = [dir::RIGHT, dir::DOWN, dir::LEFT, dir::UP][turn as usize];
                let seq = (tick / 3) as u16;
                world.handle(id, ClientMsg::Step { seq, dir });
            }
            if (tick + i as u32 * 7).is_multiple_of(100) {
                let text = "같이 사냥하실 분".to_owned();
                world.handle(id, ClientMsg::Chat { text });
            }
        }
        let mut sent = 0;
        world.tick(|_, output| {
            if let Some(frame) = black_box(output.single_frame()) {
                sent += frame.len();
            }
        });
        if tick >= WARMUP {
            times.push(started.elapsed().as_secs_f64() * 1000.0);
            bytes += sent;
        }
    }
    times.sort_by(f64::total_cmp);
    let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
    println!(
        "{label:<34} {:>7.3} {:>7.3} {:>7.3} {:>10}",
        at(0.5),
        at(0.99),
        at(1.0),
        bytes / usize::from(PEOPLE) / (TICKS as usize / 10)
    );
}
