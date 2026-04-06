//! 무기 아홉 종류의 균형을 잰다.
//! `cargo run --release -p world --example balance [solo] [newcomer] [duel] [pair] [raid] [씨앗 수]`
//! 이름을 적지 않으면 모두 잰다.
//!
//! 봇은 게임을 조금 해 본 사람 정도로 움직인다. 자기 레벨에 어울리는 몬스터 가운데 경험치를
//! 가장 빨리 주는 상대를 찾아가고, 다음 싸움을 버틸 만큼 쉬고, 물약을 마시고, 쓸모 있는 스킬을
//! 쓴다. 마을에서는 안 쓰는 장비를 팔아 물약과 무기를 사고 강화한다. 한 무기만 쓰므로 전념이
//! 쌓인다. 죽으면 레벨이 오를 때까지 그 몬스터를 피한다.

mod bot;
#[path = "../common/mod.rs"]
mod common;
mod land;
mod pair;
mod party;
mod prey;
mod raid;
mod skills;
mod solo;
mod town;

use std::sync::atomic::{AtomicUsize, Ordering};

use common::MAP;
use common::rules::Rules;
use party::Stage;
use protocol::{ItemStack, slot};
use world::{CharacterSave, Focus};

/// 재는 것 하나의 이름과, 씨앗 수를 받아 재는 함수.
type Part = (&'static str, fn(&Stage, u64));

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seeds = args.iter().find_map(|arg| arg.parse().ok()).unwrap_or(3);
    let named: Vec<&String> = args.iter().filter(|a| a.parse::<u64>().is_err()).collect();
    let stage = Stage::new(std::fs::read(MAP).expect("shared/map.bin"));
    let parts: [Part; 5] = [
        ("solo", solo),
        ("newcomer", newcomer),
        ("duel", duel),
        ("pair", pair),
        ("raid", raid),
    ];
    for (name, run) in parts {
        if named.is_empty() || named.iter().any(|own| *own == name) {
            run(&stage, seeds);
            println!();
        }
    }
}

fn solo(stage: &Stage, seeds: u64) {
    println!("혼자 1레벨에서 30레벨까지. 구간마다: 분당 처치 / 분 / 죽음 / 주로 잡은 몬스터\n");
    let runs = cross(9, seeds);
    let records = side_by_side(&runs, |&(weapon, seed)| solo::level_up(stage, weapon, seed));
    for (&(weapon, seed), record) in runs.iter().zip(&records) {
        record.print(&stage.rules.weapon(weapon).name, seed, &stage.rules);
    }
    println!("\n평균");
    for (weapon, own) in stage
        .rules
        .weapons
        .iter()
        .zip(records.chunks(seeds as usize))
    {
        let hours = mean(own.iter().map(|record| record.hours()));
        let deaths = mean(own.iter().map(|record| f64::from(record.deaths())));
        println!(
            "    {:<5} {hours:>5.1}시간, {deaths:>4.1}번 죽음",
            weapon.name
        );
    }
}

fn newcomer(stage: &Stage, seeds: u64) {
    println!("초급 구역에서 공격만 누르고 있는 1레벨 (10분)");
    let runs = cross(9, seeds);
    let found = side_by_side(&runs, |&(weapon, seed)| {
        solo::first_ten_minutes(stage, weapon, seed)
    });
    for ((weapon, _), run) in runs.iter().zip(found) {
        println!("    {:<5} {run}", stage.rules.weapon(*weapon).name);
    }
}

fn duel(stage: &Stage, _: u64) {
    const ROUNDS: u64 = 20;
    println!("같은 레벨의 몬스터와 물약 없이 한 번 싸웠을 때: 이긴 비율(남은 체력)");
    for weapon in &stage.rules.weapons {
        print!("    {:<5}", weapon.name);
        for kind in stage.rules.starters() {
            let rounds: Vec<u64> = (1..=ROUNDS).collect();
            let left = side_by_side(&rounds, |&seed| solo::duel(stage, weapon.id, kind, seed));
            let won: Vec<f64> = left.into_iter().flatten().collect();
            let rate = won.len() as u64 * 100 / ROUNDS;
            let left = 100.0 * mean(won.into_iter());
            print!(" {} {rate}%({left:.0}%)", kind.name);
        }
        println!();
    }
}

fn pair(stage: &Stage, seeds: u64) {
    println!(
        "둘이 함께: 각자의 시간당 경험치와, 같은 무기로 혼자일 때와의 비율. 가장 나은 사냥감에서."
    );
    // 앞에 적은 사람이 이끈다. 방패는 앞장서서 붙잡는다.
    let teams: [&[u8]; 8] = [
        &[2, 8],
        &[1, 8],
        &[2, 9],
        &[4, 2],
        &[5, 2],
        &[2, 2],
        &[1, 1],
        &[3, 7],
    ];
    for level in [8, 15, 22, 28] {
        println!("  {level}레벨");
        let mut alone: Vec<(f64, u32, String)> = Vec::new();
        for weapon in 1..=9 {
            let (rates, deaths, kind) = best_hunt(stage, &[weapon], level, seeds);
            alone.push((rates[0], deaths, kind));
        }
        for (weapon, (rate, deaths, kind)) in stage.rules.weapons.iter().zip(&alone) {
            println!(
                "    혼자 {:<5} {rate:>6.0}  {kind}, {deaths}번 죽음",
                weapon.name
            );
        }
        for team in teams {
            let (rates, deaths, kind) = best_hunt(stage, team, level, seeds);
            let shown = team.iter().zip(rates).map(|(&weapon, rate)| {
                let share = 100.0 * rate / alone[usize::from(weapon) - 1].0;
                format!(
                    "{} {rate:.0} ({share:.0}%)",
                    stage.rules.weapon(weapon).name
                )
            });
            let shown: Vec<String> = shown.collect();
            println!("    {}  {kind}, {deaths}번 죽음", shown.join(" + "));
        }
    }
}

/// 모두의 경험치를 더한 것이 가장 큰 사냥감에서의 기록.
fn best_hunt(stage: &Stage, team: &[u8], level: u8, seeds: u64) -> (Vec<f64>, u32, String) {
    let kinds: Vec<_> = pair::preys(stage, level).collect();
    let runs: Vec<_> = kinds
        .iter()
        .flat_map(|&kind| (1..=seeds).map(move |seed| (kind, seed)))
        .collect();
    let all = side_by_side(&runs, |&(kind, seed)| {
        pair::hunt(stage, team, level, kind, seed)
    });
    let of_kind = kinds
        .iter()
        .zip(all.chunks(seeds as usize))
        .map(|(kind, own)| {
            let each = |i: usize| mean(own.iter().map(|(rates, _)| rates[i]));
            let rates: Vec<f64> = (0..team.len()).map(each).collect();
            let deaths = own.iter().map(|(_, deaths)| deaths).sum();
            (rates, deaths, kind.name.clone())
        });
    let sum = |rates: &[f64]| rates.iter().sum::<f64>();
    of_kind
        .max_by(|(a, ..), (b, ..)| sum(a).total_cmp(&sum(b)))
        .expect("someone to hunt")
}

fn raid(stage: &Stage, seeds: u64) {
    println!("보스: 처치 시간(초)과 한 판에 죽은 횟수");
    let teams: [(&str, u8, &[u8]); 14] = [
        ("딜러 여섯", 30, &[1, 2, 3, 6, 7, 2]),
        ("카타나 여섯", 30, &[2; 6]),
        ("활 여섯", 30, &[7; 6]),
        ("지팡이 여섯", 30, &[6; 6]),
        ("큰 방패와 딜러 다섯", 30, &[4, 1, 2, 3, 6, 7]),
        ("오브와 딜러 다섯", 30, &[8, 1, 2, 3, 6, 7]),
        ("염주와 딜러 다섯", 30, &[9, 1, 2, 3, 6, 7]),
        ("방패, 오브, 염주, 딜러 셋", 30, &[4, 8, 9, 1, 2, 7]),
        ("딜러 열", 30, &[1, 2, 3, 6, 7, 1, 2, 3, 6, 7]),
        ("섞어서 열", 30, &[4, 5, 8, 9, 1, 2, 3, 6, 7, 2]),
        ("딜러 여섯", 22, &[1, 2, 3, 6, 7, 2]),
        ("방패, 오브, 염주, 딜러 셋", 22, &[4, 8, 9, 1, 2, 7]),
        ("딜러 열", 22, &[1, 2, 3, 6, 7, 1, 2, 3, 6, 7]),
        ("섞어서 열", 25, &[4, 5, 8, 9, 1, 2, 3, 6, 7, 2]),
    ];
    for (label, level, team) in teams {
        let seeds: Vec<u64> = (1..=seeds).collect();
        let all = side_by_side(&seeds, |&seed| raid::raid(stage, team, level, seed));
        let times: Vec<String> = all
            .iter()
            .map(|one| one.seconds.map_or("못 잡음".into(), |s| format!("{s:.0}")))
            .collect();
        let deaths: Vec<String> = all.iter().map(|one| one.deaths.to_string()).collect();
        println!(
            "    {level}레벨 {label}: {}초, 죽음 {}",
            times.join(" "),
            deaths.join(" ")
        );
    }
}

/// `level`인 사람이 보통 갖추고 있을 장비와 전념. `solo`의 봇이 갖춘 것과 비슷하다.
pub fn usual(rules: &Rules, weapon: u8, level: u8) -> CharacterSave {
    let tier = (level - 1) / 10 + 1;
    let pick = |slot: &str, kind: Option<u8>| {
        let mut all = rules.items.iter();
        let found = all.find(|item| {
            item.tier == tier && item.grade == 0 && item.slot == slot && item.weapon == kind
        });
        found.expect("every tier has common gear").id
    };
    let gear = |uid, item, plus, slot| ItemStack {
        uid,
        item,
        plus,
        slot,
    };
    let mut focus = Focus::default();
    focus.counts[usize::from(weapon) - 1] = level / 10;
    // 단계가 끝날 무렵에 강화도 끝난다.
    let progress = (level - 1) % 10 + 1;
    let plus = |goals: [u16; 3]| (goals[usize::from(tier) - 1] * u16::from(progress) + 5) / 10;
    CharacterSave {
        level,
        hp_potion: 99,
        mp_potion: 99,
        items: vec![
            gear(
                1,
                pick("weapon", Some(weapon)),
                plus(town::WEAPON_PLUS),
                slot::MAIN,
            ),
            gear(2, pick("armor", None), plus(town::ARMOR_PLUS), slot::ARMOR),
        ],
        next_uid: 3,
        focus,
        ..CharacterSave::new_guest("보통".into(), weapon)
    }
}

/// 무기마다 씨앗 1부터 `seeds`까지.
fn cross(weapons: u8, seeds: u64) -> Vec<(u8, u64)> {
    (1..=weapons)
        .flat_map(|weapon| (1..=seeds).map(move |seed| (weapon, seed)))
        .collect()
}

fn mean(all: impl Iterator<Item = f64>) -> f64 {
    let (sum, count) = all.fold((0.0, 0), |(sum, count), x| (sum + x, count + 1));
    sum / f64::from(count.max(1))
}

/// 코어의 절반만 써서 나란히 돌리고, 결과를 순서대로 돌려준다.
fn side_by_side<T: Sync, R: Send>(all: &[T], run: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers = (0..(cores / 2).max(1)).map(|_| {
            scope.spawn(|| {
                let mut own = Vec::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(one) = all.get(i) else {
                        return own;
                    };
                    own.push((i, run(one)));
                }
            })
        });
        let workers: Vec<_> = workers.collect();
        let all = workers.into_iter().flat_map(|own| own.join().unwrap());
        all.collect()
    });
    done.sort_unstable_by_key(|&(i, _)| i);
    done.into_iter().map(|(_, result)| result).collect()
}
