//! 사냥하는 봇의 판단. 브라우저처럼 화면에 보이는 것과 내게 온 숫자만 쓴다.

use std::time::Duration;

use protocol::{ClientMsg, reject};
use rand::RngExt;
use rand::rngs::SmallRng;
use rand::seq::IndexedRandom;
use tokio::time::Instant;

use crate::arms::Arms;
use crate::behavior::Scene;
use crate::map::{Place, Pos};
use crate::pilgrim::Pilgrim;
use crate::rules::{MonsterKind, distance, in_town};
use crate::town::Errands;
use crate::walker::Walker;

/// 마을로 돌아온 봇이 다시 싸우러 가는 체력(%).
const RESTED: u8 = 90;
/// 물약을 마시는 체력과 마력(%).
const DRINK_BELOW: [u8; 2] = [40, 25];
/// 때릴 수 없다고 거절당한 몬스터를 다시 노리기까지. 자기 자리로 돌아가는 중일 수 있다.
const GIVE_UP: Duration = Duration::from_secs(5);
/// 가방이 이만큼 차면 팔러 간다.
const HEAVY: usize = 20;
/// 물약이 떨어졌을 때 이만큼 있으면 사러 간다.
const SHOPPING_GOLD: u32 = 40;
/// 볼일을 마치고 다음 볼일을 보러 갈 때까지.
const TRIP_EVERY: Duration = Duration::from_secs(60);

pub struct Hunter {
    pub walker: Walker,
    pub arms: Arms,
    /// 고른 구역. 고르지 않았으면 `Place::Anywhere`다.
    place: Place,
    errands: Errands,
    pilgrim: Pilgrim,
    /// 버거운 상대에게 덤벼 죽을 때까지 싸운다.
    reckless: bool,
    /// 체력(%)이 이보다 낮으면 마을로 달아난다.
    flee_below: u8,
    /// 쉬거나 볼일을 보러 마을로 가고 있거나 마을에 있다.
    homeward: bool,
    /// 이때부터 다시 볼일을 보러 갈 수 있다.
    trip_at: Instant,
    target: Option<u16>,
    /// 때리지 못한 몬스터와 다시 노려도 되는 때.
    avoid: Option<(u16, Instant)>,
}

impl Hunter {
    pub fn new(place: Place, pilgrim: Pilgrim, mut rng: SmallRng) -> Self {
        let arms = Arms::new(&mut rng);
        Self {
            // 넷 중 하나는 물러설 줄 모르게 해서 죽고 부활하는 일도 꾸준히 생기게 한다.
            reckless: rng.random_ratio(1, 4),
            flee_below: rng.random_range(20..=45),
            errands: Errands::new(arms.swaps),
            place,
            pilgrim,
            arms,
            walker: Walker::new(rng),
            homeward: false,
            trip_at: Instant::now(),
            target: None,
            avoid: None,
        }
    }

    /// 나를 때린 몬스터. 노리던 상대와 아직 싸우기 전이면 이쪽부터 맞선다.
    pub fn hurt_by(&mut self, monster: u16) {
        if self.target.is_none() || self.target != self.arms.engaged {
            self.target = Some(monster);
        }
    }

    /// 환생했다. 첫 장비로 갈아입고 다시 나간다.
    pub fn reborn(&mut self) {
        self.go_home();
    }

    /// 앞의 요청에 바로 이어 보낼 것.
    pub fn again(&mut self) -> Option<ClientMsg> {
        self.pilgrim.again()
    }

    pub fn rejected(&mut self, code: u8) {
        if code == reject::NOT_FOUND
            && let Some(target) = self.arms.engaged
        {
            self.give_up(target);
        }
    }

    pub fn next_dir(&mut self, scene: Scene<'_>) -> Option<u8> {
        self.plan(scene);
        if self.homeward {
            return match in_town(scene.at) {
                true => None,
                false => self.walker.roam(scene, Place::Town),
            };
        }
        let weapon = scene.own.weapon()?;
        if let Some((target, at)) = self.pick_target(scene) {
            if !in_town(scene.at) && distance(scene.at, at) <= weapon.range {
                return None;
            }
            let dir = self.walker.walk_to(at, scene);
            if dir.is_none() {
                self.give_up(target);
            }
            return dir;
        }
        // 보이는 것이 없으면 그런 몬스터가 사는 구역을 돌아다닌다.
        let zone = self.prey(scene)?.choose(&mut self.walker.rng)?.zone;
        self.walker.roam(scene, Place::Zone(zone))
    }

    pub fn next_act(&mut self, scene: Scene<'_>) -> Option<ClientMsg> {
        if self.arms.can_deal(scene) {
            let rng = &mut self.walker.rng;
            if let Some(wish) = self.pilgrim.next(scene, rng) {
                return Some(wish);
            }
            let home = in_town(scene.at) && in_town(scene.confirmed);
            if home
                && self.homeward
                && let Some(deal) = self.errands.next(scene, rng)
            {
                return Some(deal);
            }
        }
        if !self.reckless
            && let Some(drink) = self.arms.drink(scene, DRINK_BELOW)
        {
            return Some(drink);
        }
        let outside = !in_town(scene.at) && !in_town(scene.confirmed);
        let target = match outside && !self.homeward {
            true => self.pick_target(scene),
            false => None,
        };
        self.arms.fight(scene, target, &mut self.walker.rng)
    }

    /// 마을로 돌아갈지, 다시 나갈지 정한다.
    fn plan(&mut self, scene: Scene<'_>) {
        let Some(me) = scene.own.stats() else {
            return;
        };
        let due = self.pilgrim.is_due(scene);
        if self.homeward {
            let done = self.errands.is_done() && me.hp_pct() >= RESTED && !due;
            if in_town(scene.at) && done {
                self.homeward = false;
                self.trip_at = Instant::now() + TRIP_EVERY;
                self.walker.forget();
            }
        } else {
            let heavy = scene.own.gear().loose().count() >= HEAVY;
            let thirsty = me.hp_potion == 0 && me.gold >= SHOPPING_GOLD;
            let trip = (heavy || thirsty || in_town(scene.at)) && Instant::now() >= self.trip_at;
            let weak = !self.reckless && me.hp_pct() < self.flee_below;
            if trip || weak || due {
                self.go_home();
            }
        }
    }

    fn go_home(&mut self) {
        self.homeward = true;
        self.errands.restart();
        self.target = None;
        self.walker.forget();
    }

    /// 싸우던 상대가 아직 보이면 그대로, 아니면 알맞은 것 중 가장 가까운 것.
    fn pick_target(&mut self, scene: Scene<'_>) -> Option<(u16, Pos)> {
        let now = Instant::now();
        let avoid = self.avoid.filter(|&(_, until)| now < until);
        let avoid = avoid.map(|(id, _)| id);
        let kept = self.target.filter(|&id| Some(id) != avoid);
        let current = kept.and_then(|id| scene.view.monster_at(id).map(|at| (id, at)));
        let picked = current.or_else(|| {
            let prey = self.prey(scene)?;
            scene
                .view
                .monsters()
                .filter(|&(id, kind, _)| Some(id) != avoid && prey.iter().any(|p| p.id == kind.id))
                .map(|(id, _, at)| (id, at))
                .min_by_key(|&(id, at)| (distance(scene.at, at), id))
        });
        self.target = picked.map(|(id, _)| id);
        picked
    }

    /// 지금 손에 든 무기와 장비로 덤빌 상대들. 구역을 골랐으면 거기 사는 것만이고,
    /// 그 가운데 알맞은 것이 없으면 아무것에나 덤빈다.
    fn prey<'a>(&self, scene: Scene<'a>) -> Option<Vec<&'a MonsterKind>> {
        let level = scene.own.stats()?.level;
        let me = scene.own.gear();
        let me = scene.rules.ability(level, me.items(), me.boons())?;
        let weapon = scene.own.weapon()?;
        let fit = match self.reckless {
            true => scene.rules.dangerous_prey(weapon, me),
            false => scene.rules.prey(weapon, me),
        };
        let mut prey: Vec<_> = fit.iter().collect();
        if let Place::Zone(zone) = self.place {
            prey.retain(|kind| kind.zone == zone);
            if prey.is_empty() {
                prey.extend(scene.rules.residents(zone));
            }
        }
        Some(prey)
    }

    fn give_up(&mut self, monster: u16) {
        self.avoid = Some((monster, Instant::now() + GIVE_UP));
        self.target.take_if(|target| *target == monster);
    }
}

#[cfg(test)]
mod tests;
