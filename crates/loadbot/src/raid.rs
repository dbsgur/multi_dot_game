//! 보스 제단에 모여 보스와 싸우는 봇. 물러나지 않고, 죽으면 부활해서 다시 걸어간다.

use protocol::ClientMsg;
use rand::RngExt;
use rand::rngs::SmallRng;

use crate::arms::Arms;
use crate::behavior::Scene;
use crate::map::{Place, Pos, around};
use crate::rules::{distance, in_town};
use crate::walker::Walker;

/// 보스를 기다리는 동안 제단에서 이만큼 안을 돌아다닌다.
pub const GATHER_RADIUS: u8 = 8;
/// 물약을 마시는 체력과 마력(%).
const DRINK_BELOW: [u8; 2] = [40, 25];

pub struct Raider {
    pub walker: Walker,
    pub arms: Arms,
    /// 보스를 기다리는 곳.
    place: Place,
    /// 내려칠 자리를 피하는지. 맞는 봇도 있어야 한다.
    dodges: bool,
    /// 보스를 기다리는 동안 나를 때린 몬스터.
    attacker: Option<u16>,
}

impl Raider {
    pub fn new(place: Place, mut rng: SmallRng) -> Self {
        Self {
            place,
            arms: Arms::new(&mut rng),
            dodges: rng.random(),
            walker: Walker::new(rng),
            attacker: None,
        }
    }

    pub fn hurt_by(&mut self, monster: u16) {
        self.attacker = Some(monster);
    }

    pub fn next_dir(&mut self, scene: Scene<'_>) -> Option<u8> {
        if self.dodges
            && let Some((at, radius)) = scene.view.slam()
        {
            if distance(scene.at, at) > radius {
                return None;
            }
            let safe = around(scene.map, at, radius + 1)
                .filter(|&pos| distance(pos, at) > radius)
                .min_by_key(|&pos| distance(pos, scene.at))?;
            return self.walker.walk_to(safe, scene);
        }
        if let Some((_, at)) = self.target(scene) {
            let range = scene.own.weapon()?.range;
            return match distance(scene.at, at) <= range {
                true => None,
                false => self.walker.walk_to(at, scene),
            };
        }
        self.walker.roam(scene, self.place)
    }

    pub fn next_act(&mut self, scene: Scene<'_>) -> Option<ClientMsg> {
        if let Some(drink) = self.arms.drink(scene, DRINK_BELOW) {
            return Some(drink);
        }
        let outside = !in_town(scene.at) && !in_town(scene.confirmed);
        let target = self.target(scene).filter(|_| outside);
        self.arms.fight(scene, target, &mut self.walker.rng)
    }

    fn target(&self, scene: Scene<'_>) -> Option<(u16, Pos)> {
        let attacker = || {
            let id = self.attacker?;
            Some((id, scene.view.monster_at(id)?))
        };
        scene.view.boss().or_else(attacker)
    }
}

#[cfg(test)]
mod tests {
    use protocol::ServerMsg;
    use rand::SeedableRng;

    use super::*;
    use crate::rules::tests::RULES;
    use crate::testing::Fake;

    const BOW: u8 = 7;
    const BOSS: u16 = 900;

    fn raider(dodges: bool) -> Raider {
        let place = Place::Around(RULES.boss.altar(), GATHER_RADIUS);
        let mut raider = Raider::new(place, SmallRng::seed_from_u64(1));
        (raider.dodges, raider.arms.swaps) = (dodges, false);
        raider
    }

    #[test]
    fn waits_around_the_altar_and_fights_the_boss_when_it_comes() {
        let altar = RULES.boss.altar();
        let mut fake = Fake::new(BOW, 20, (altar.0 - 30, altar.1));
        let mut raider = raider(true);
        for _ in 0..200 {
            let dir = raider.next_dir(fake.scene());
            fake.walk(dir);
        }
        assert!(distance(fake.at, altar) <= GATHER_RADIUS);
        fake.boss(BOSS);
        while fake.walk(raider.next_dir(fake.scene())) {}
        assert!(distance(fake.at, altar) <= RULES.weapon(BOW).unwrap().range);
        assert!(matches!(
            raider.next_act(fake.scene()),
            Some(ClientMsg::Skill { target: BOSS, .. })
        ));
    }

    #[test]
    fn some_step_out_of_the_marked_ground_and_wait_there() {
        for dodges in [true, false] {
            let mut fake = Fake::new(1, 20, RULES.boss.altar());
            let (x, y) = fake.boss(BOSS);
            let radius = RULES.boss.slam_radius;
            fake.frame(&[ServerMsg::Slam {
                x,
                y,
                radius,
                ms: 1500,
            }]);
            let mut raider = raider(dodges);
            while fake.walk(raider.next_dir(fake.scene())) {}
            assert_eq!(distance(fake.at, (x, y)) > radius, dodges);
        }
    }
}
