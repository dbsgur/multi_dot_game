//! 안전지대를 오가는 봇의 판단. 될 수 없는 이동도 일부러 청해 서버가 제대로 거절하는지 본다.

use std::ops::Range;
use std::time::Duration;

use protocol::ClientMsg;
use rand::RngExt;
use rand::seq::{IndexedRandom, IteratorRandom};
use tokio::time::Instant;

use crate::behavior::Scene;
use crate::map::Place;
use crate::rules::zones;
use crate::town::Townie;

/// 다음 이동을 청하기까지(ms). 다시 건너갈 수 있을 때까지의 3초보다 짧을 때도 있다.
const TRAVEL_EVERY: Range<u64> = 500..12_000;

pub struct Voyager {
    pub townie: Townie,
    travel_at: Instant,
    /// 바로 한 번 더 보낼 요청. 같은 틱에 두 번 와도 한 번만 되어야 한다.
    again: Option<u8>,
}

impl Voyager {
    pub fn new(townie: Townie) -> Self {
        Self {
            townie,
            travel_at: Instant::now(),
            again: None,
        }
    }

    /// 앞의 요청에 바로 이어 보낼 것. 답을 기다리지 않는다.
    pub fn again(&mut self) -> Option<ClientMsg> {
        let travel = self.again.take().map(|zone| ClientMsg::Travel { zone });
        travel.or_else(|| self.townie.again())
    }

    pub fn next_dir(&mut self, scene: Scene<'_>) -> Option<u8> {
        // 찾아가던 곳에 닿았으면 거기에 머문다.
        if self.townie.place != Place::Town && self.townie.place.holds(scene.confirmed) {
            self.settle(Place::Town);
        }
        self.townie.next_dir(scene)
    }

    pub fn next_act(&mut self, scene: Scene<'_>) -> Option<ClientMsg> {
        let now = Instant::now();
        if now < self.travel_at || !self.townie.arms.can_deal(scene) {
            return self.townie.next_act(scene);
        }
        let rng = &mut self.townie.walker.rng;
        self.travel_at = now + Duration::from_millis(rng.random_range(TRAVEL_EVERY));
        let me = scene.own.traveller(scene.confirmed);
        // 넷 중 하나는 아무 번호나 부른다. 가 보지 않은 곳, 사냥터, 없는 구역, 지금 있는 곳도 나온다.
        // 걸어서 찾아가는 동안에도 그렇게 해서, 안전지대 밖에서는 되지 않는지 본다.
        if self.townie.place != Place::Town || rng.random_ratio(1, 4) {
            let zone = rng.random_range(0..=zones().len() as u8);
            return Some(ClientMsg::Travel { zone });
        }
        let towns = zones().iter().filter(|zone| zone.safe);
        let (known, new): (Vec<_>, Vec<_>) = towns.partition(|town| me.visited.has(town));
        if rng.random()
            && let Some(town) = new.choose(rng)
        {
            self.settle(Place::Zone(town.id));
            return None;
        }
        let elsewhere = known
            .iter()
            .filter(|town| !Place::Zone(town.id).holds(me.at));
        let zone = elsewhere.choose(rng)?.id;
        if me.reach(zone, scene.view.tick()).is_ok() && rng.random() {
            self.again = known.choose(rng).map(|town| town.id);
        }
        Some(ClientMsg::Travel { zone })
    }

    /// 이제부터 `place`에서 지낸다.
    fn settle(&mut self, place: Place) {
        self.townie.place = place;
        self.townie.walker.forget();
    }
}

#[cfg(test)]
mod tests;
