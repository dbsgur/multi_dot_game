use std::collections::HashSet;

use protocol::{ServerMsg, reject};
use rand::SeedableRng;
use rand::rngs::SmallRng;

use super::*;
use crate::pilgrim::Pilgrim;
use crate::testing::{Fake, ME};

/// `visited`를 가 본 봇이 마을에서 시작해 `seconds`초 동안 청한 이동의 답들과 끝날 때 가 본 곳.
async fn roam(visited: u8, seconds: u64) -> (HashSet<Result<u8, u8>>, u8) {
    let mut fake = Fake::new(1, 1, (128, 128));
    fake.visited = visited;
    fake.greet(&[0; 9]);
    let rng = SmallRng::seed_from_u64(1);
    let townie = Townie::new(Place::Town, Pilgrim::new(false), rng);
    let mut voyager = Voyager::new(townie);
    let mut answers = HashSet::new();
    for _ in 0..seconds * 10 / 3 {
        tokio::time::advance(Duration::from_millis(300)).await;
        fake.tick += 2;
        if fake.walk(voyager.next_dir(fake.scene())) {
            let (x, y) = fake.at;
            tread(&mut fake, |_| ServerMsg::StepAck {
                seq: 0,
                x,
                y,
                ok: true,
            });
        }
        let mut next = voyager.next_act(fake.scene());
        while let Some(msg) = next {
            let ClientMsg::Travel { zone } = msg else {
                panic!("1레벨 빈손이 {msg:?}");
            };
            let me = fake.own.traveller(fake.at);
            let answer = me.reach(zone, fake.tick + 1);
            answers.insert(answer.map(|to| to.id));
            fake.own.asked(&msg);
            match answer {
                Ok(to) => {
                    // 어느 땅의 한가운데든 `split_map`에서는 걸을 수 있다.
                    fake.at = crate::map::tiles().find(|&at| to.wakes(at)).unwrap();
                    let (x, y) = fake.at;
                    voyager.townie.walker.forget();
                    tread(&mut fake, |id| ServerMsg::Teleport { id, x, y });
                }
                Err(code) => fake.frame(&[ServerMsg::Reject { code }]),
            }
            next = voyager.again();
        }
    }
    let end = fake.own.traveller(fake.at);
    (answers, end.visited.0)
}

/// 디딘 자리를 알리고, 처음 온 안전지대면 그것도 알린다.
fn tread(fake: &mut Fake, msg: impl Fn(u16) -> ServerMsg) {
    let before = fake.own.traveller(fake.at).visited;
    let after = before.with(fake.at);
    let news = ServerMsg::Visited { zones: after.0 };
    let told = [msg(ME), news];
    fake.frame(&told[..1 + usize::from(after != before)]);
}

#[tokio::test(start_paused = true)]
async fn every_known_town_is_reached_and_every_refusal_is_heard() {
    let (answers, _) = roam(0b11111, 1_200).await;
    let towns = zones().iter().filter(|zone| zone.safe);
    let reasons = [reject::OUT_OF_RANGE, reject::NOT_FOUND, reject::COOLDOWN];
    let all = towns.map(|town| Ok(town.id));
    let all = all.chain(reasons.map(Err)).collect();
    assert_eq!(answers, all);
}

#[tokio::test(start_paused = true)]
async fn unknown_towns_are_found_on_foot() {
    let (answers, visited) = roam(1, 1_800).await;
    assert_eq!(visited, 0b11111);
    assert!(answers.iter().filter(|answer| answer.is_ok()).count() > 1);
}
