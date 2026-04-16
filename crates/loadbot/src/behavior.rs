//! 봇이 다음에 무엇을 할지 정한다. 접속과 이동 확인은 `bot`이 맡는다.

use std::time::Duration;

use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use protocol::ClientMsg;
use rand::rngs::SmallRng;
use serde::Serialize;

use crate::check::{Own, View};
use crate::hunt::Hunter;
use crate::map::{Map, Place, Pos};
use crate::pilgrim::Pilgrim;
use crate::raid::{GATHER_RADIUS, Raider};
use crate::rules::{Rules, Zone};
use crate::town::Townie;
use crate::voyager::Voyager;
use crate::walker::Walker;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Behavior {
    /// 둘레에서 무작위로 고른 곳을 계속 옮겨 다니며 맵 전체로 퍼진다
    Walk,
    /// 모두 한곳에 모여 그 안에서 계속 움직인다. 구역을 고르지 않으면 마을 한가운데다
    Crowd,
    /// 마을을 나가 알맞은 몬스터를 찾아 싸우고, 얻은 것으로 마을에서 장비를 갖춘다
    Hunt,
    /// 보스 제단에 모여 보스와 싸운다
    Boss,
    /// 마을에서 사고팔기, 강화, 갈아입기, 채팅, 차단, 환생을 쉬지 않고 한다
    Town,
    /// 안전지대를 걸어서 찾아가고 바로 오가며, 그 사이에 마을에서 하는 일을 한다
    Travel,
}

const CROWD_CENTER: Pos = (128, 128);
const CROWD_RADIUS: u8 = 8;

impl Behavior {
    /// 어디에서 하는지. 고른 구역에서 할 수 없는 일이면 오류다.
    pub fn place(self, zone: Option<&Zone>, map: &Map, rules: &Rules) -> Result<Place> {
        let chosen = zone.map(|zone| Place::Zone(zone.id));
        Ok(match self {
            Self::Walk => chosen.unwrap_or(Place::Anywhere),
            Self::Crowd => {
                let center = match zone {
                    Some(zone) => map
                        .clearing(zone.id, CROWD_RADIUS)
                        .context("이 구역에는 모일 만한 자리가 없다")?,
                    None => CROWD_CENTER,
                };
                Place::Around(center, CROWD_RADIUS)
            }
            Self::Hunt => {
                let place = chosen.unwrap_or(Place::Anywhere);
                ensure!(place.is_wild(rules), "이 구역에는 사냥할 몬스터가 없다");
                place
            }
            Self::Boss => {
                ensure!(
                    zone.is_none(),
                    "보스는 제단에만 나온다. 구역을 고를 수 없다"
                );
                Place::Around(rules.boss.altar(), GATHER_RADIUS)
            }
            Self::Town => {
                ensure!(
                    zone.is_none_or(|zone| zone.safe),
                    "안전지대가 아니면 거래할 수 없다"
                );
                chosen.unwrap_or(Place::Town)
            }
            Self::Travel => {
                ensure!(
                    zone.is_none(),
                    "안전지대를 모두 돌아다닌다. 구역을 고를 수 없다"
                );
                Place::Town
            }
        })
    }
}

/// 봇이 서버에게 들어서 아는 것.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub rules: &'a Rules,
    pub map: &'a Map,
    pub view: &'a View<'a>,
    pub own: &'a Own<'a>,
    /// 아직 답을 못 받은 이동까지 반영한 자리.
    pub at: Pos,
    /// 서버가 마지막으로 알려 준 내 자리.
    pub confirmed: Pos,
}

pub enum Brain {
    Walk(Walker, Place),
    Hunt(Hunter),
    Boss(Raider),
    Town(Townie),
    Travel(Voyager),
}

impl Brain {
    /// `place`는 `behavior`를 하는 곳, `reborns`는 30레벨이 되면 환생하는지.
    pub fn new(behavior: Behavior, place: Place, reborns: bool, rng: SmallRng) -> Self {
        let pilgrim = Pilgrim::new(reborns);
        match behavior {
            Behavior::Walk | Behavior::Crowd => Self::Walk(Walker::new(rng), place),
            Behavior::Hunt => Self::Hunt(Hunter::new(place, pilgrim, rng)),
            Behavior::Boss => Self::Boss(Raider::new(place, rng)),
            Behavior::Town => Self::Town(Townie::new(place, pilgrim, rng)),
            Behavior::Travel => Self::Travel(Voyager::new(Townie::new(place, pilgrim, rng))),
        }
    }

    /// 자리가 예상과 달라져 세워 둔 길을 못 쓰게 됐을 때 부른다.
    pub fn forget_path(&mut self) {
        match self {
            Self::Walk(walker, _) => walker.forget(),
            Self::Hunt(hunter) => hunter.walker.forget(),
            Self::Boss(raider) => raider.walker.forget(),
            Self::Town(townie) => townie.walker.forget(),
            Self::Travel(voyager) => voyager.townie.walker.forget(),
        }
    }

    /// 지금 걸을 필요가 없거나 길을 못 찾으면 `None`. 다음 차례에 다른 곳을 고른다.
    pub fn next_dir(&mut self, scene: Scene<'_>) -> Option<u8> {
        match self {
            Self::Walk(walker, place) => walker.roam(scene, *place),
            Self::Hunt(hunter) => hunter.next_dir(scene),
            Self::Boss(raider) => raider.next_dir(scene),
            Self::Town(townie) => townie.next_dir(scene),
            Self::Travel(voyager) => voyager.next_dir(scene),
        }
    }

    /// 걷기와 말하기를 뺀 다음 요청.
    pub fn next_act(&mut self, scene: Scene<'_>) -> Option<ClientMsg> {
        match self {
            Self::Walk(..) => None,
            Self::Hunt(hunter) => hunter.next_act(scene),
            Self::Boss(raider) => raider.next_act(scene),
            Self::Town(townie) => townie.next_act(scene),
            Self::Travel(voyager) => voyager.next_act(scene),
        }
    }

    /// 답이 다른 요청의 것과 섞이지 않고 하나 더 청할 수 있는지.
    pub fn can_deal(&self, scene: Scene<'_>) -> bool {
        let arms = match self {
            Self::Walk(..) => {
                return !scene.own.is_waiting() && scene.own.blocks().waiting_since().is_none();
            }
            Self::Hunt(hunter) => &hunter.arms,
            Self::Boss(raider) => &raider.arms,
            Self::Town(townie) => &townie.arms,
            Self::Travel(voyager) => &voyager.townie.arms,
        };
        arms.can_deal(scene)
    }

    /// 방금 보낸 요청에 바로 이어 보낼 것.
    pub fn again(&mut self) -> Option<ClientMsg> {
        match self {
            Self::Hunt(hunter) => hunter.again(),
            Self::Town(townie) => townie.again(),
            Self::Travel(voyager) => voyager.again(),
            _ => None,
        }
    }

    /// 내가 환생했다.
    pub fn reborn(&mut self) {
        if let Self::Hunt(hunter) = self {
            hunter.reborn();
        }
    }

    /// 몬스터 `src`에게 맞았다.
    pub fn hurt_by(&mut self, src: u16) {
        match self {
            Self::Hunt(hunter) => hunter.hurt_by(src),
            Self::Boss(raider) => raider.hurt_by(src),
            _ => {}
        }
    }

    pub fn rejected(&mut self, code: u8) {
        if let Self::Hunt(hunter) = self {
            hunter.rejected(code);
        }
    }

    /// 요청이 받아들여져 `wait` 동안 다시 할 수 없다.
    pub fn accepted(&mut self, id: u8, wait: Duration) {
        match self {
            Self::Hunt(hunter) => hunter.arms.accepted(id, wait),
            Self::Boss(raider) => raider.arms.accepted(id, wait),
            Self::Town(townie) => townie.arms.accepted(id, wait),
            Self::Travel(voyager) => voyager.townie.arms.accepted(id, wait),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use rand::SeedableRng;

    use super::*;
    use crate::rules::tests::RULES;
    use crate::rules::{in_town, zones};
    use crate::testing::Fake;

    fn named(key: &str) -> Option<&'static Zone> {
        zones().iter().find(|zone| zone.key == key)
    }

    fn walk(behavior: Behavior, zone: Option<&Zone>, from: Pos, steps: usize) -> Vec<Pos> {
        let mut fake = Fake::new(1, 1, from);
        let place = behavior.place(zone, fake.map, &RULES).unwrap();
        let mut brain = Brain::new(behavior, place, false, SmallRng::seed_from_u64(7));
        let mut visited = Vec::new();
        for _ in 0..steps {
            let dir = brain.next_dir(fake.scene());
            if fake.walk(dir) {
                visited.push(fake.at);
            }
        }
        visited
    }

    #[test]
    fn walk_spreads_over_the_map_and_avoids_walls() {
        let visited = walk(Behavior::Walk, None, (128, 128), 20_000);
        assert!(visited.len() > 19_000);
        let quadrants: HashSet<_> = visited.iter().map(|(x, y)| (x / 128, y / 128)).collect();
        assert!(quadrants.len() >= 4);
    }

    #[test]
    fn crowd_gathers_and_keeps_moving_inside_the_spot() {
        let visited = walk(Behavior::Crowd, None, (240, 128), 1_000);
        assert!(visited.len() > 900);
        let spot = Place::Around(CROWD_CENTER, CROWD_RADIUS);
        assert!(visited[200..].iter().all(|&at| spot.holds(at)));
    }

    #[test]
    fn a_chosen_zone_is_where_they_walk_and_gather() {
        for zone in zones().iter().filter(|zone| !zone.safe) {
            for behavior in [Behavior::Walk, Behavior::Crowd] {
                let visited = walk(behavior, Some(zone), (128, 128), 1_000);
                assert!(visited.len() > 900);
                let place = Place::Zone(zone.id);
                let arrived = visited.iter().position(|&at| place.holds(at));
                let stay = &visited[arrived.unwrap()..];
                let inside = stay.iter().filter(|&&at| place.holds(at));
                let (inside, all) = (inside.count(), stay.len());
                assert!(inside * 2 > all, "{}, {all}칸 중 {inside}", zone.key);
            }
        }
        let advanced = named("advanced").unwrap();
        let visited = walk(Behavior::Crowd, Some(advanced), (128, 128), 1_000);
        let place = Place::Zone(advanced.id);
        let arrived = visited.iter().position(|&at| place.holds(at));
        // 구역에 들어서고 모일 자리까지는 더 걷는다.
        let spread: HashSet<_> = visited[arrived.unwrap() + 200..].iter().collect();
        assert!(spread.len() <= 17 * 17);
    }

    #[test]
    fn what_cannot_be_done_in_a_zone_is_refused_before_anyone_joins() {
        let map = Map::load().unwrap();
        let place = |behavior: Behavior, key| behavior.place(named(key), &map, &RULES);
        assert!(place(Behavior::Hunt, "town").is_err());
        assert!(place(Behavior::Town, "beginner").is_err());
        assert!(place(Behavior::Boss, "advanced").is_err());
        assert!(place(Behavior::Travel, "town").is_err());
        assert_eq!(place(Behavior::Town, "town").unwrap(), Place::Zone(0));
        assert_eq!(place(Behavior::Hunt, "middle").unwrap(), Place::Zone(2));
        // 몬스터가 있어야 할 곳인지에 따라 볼 것이 다르다.
        let wild = |behavior: Behavior, zone| {
            let place = behavior.place(zone, &map, &RULES);
            place.unwrap().is_wild(&RULES)
        };
        assert!(
            [Behavior::Walk, Behavior::Hunt, Behavior::Boss].map(|b| wild(b, None)) == [true; 3]
        );
        assert!(!wild(Behavior::Crowd, None) && wild(Behavior::Crowd, named("middle")));
        assert!(!wild(Behavior::Town, None) && !wild(Behavior::Walk, named("town")));
        assert!(in_town(CROWD_CENTER));
        for zone in zones() {
            let has_prey = RULES.residents(zone.id).next().is_some();
            let hunt = Behavior::Hunt.place(Some(zone), &map, &RULES);
            assert_eq!(hunt.is_ok(), has_prey, "{}", zone.key);
            assert_eq!(wild(Behavior::Crowd, Some(zone)), has_prey, "{}", zone.key);
        }
    }
}
