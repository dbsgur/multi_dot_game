//! 환생하는 봇의 판단. 은혜를 고루 고르고, 될 수 없는 환생도 일부러 청해 서버가 제대로 거절하는지 본다.

use std::time::Duration;

use protocol::{ClientMsg, boon};
use rand::RngExt;
use rand::rngs::SmallRng;
use rand::seq::IteratorRandom;
use tokio::time::Instant;

use crate::behavior::Scene;
use crate::rules::{Life, MAX_LEVEL, WEAPON_KINDS, Wish, in_town};

const BOONS: [u8; 4] = [boon::SLOT, boon::COOLDOWN, boon::POWER, boon::SPEED];
/// 없는 은혜, 무기를 고르지 않았거나 없는 무기, 무기가 필요 없는데 고른 것.
const NONSENSE: [(u8, u8); 5] = [
    (0, 0),
    (boon::SPEED + 1, 1),
    (boon::COOLDOWN, 0),
    (boon::POWER, WEAPON_KINDS + 1),
    (boon::SLOT, 1),
];
/// 될 수 없는 환생을 다시 청하기까지(초).
const DARE_EVERY: std::ops::Range<u64> = 15..45;
/// 가방이 넘쳐 거절당했으면 이만큼 정리하고 다시 청한다.
const AFTER_REFUSAL: Duration = Duration::from_secs(10);

pub struct Pilgrim {
    /// 봇의 절반은 30레벨로 남는다. 높은 레벨의 사냥도 이어져야 한다.
    willing: bool,
    /// 30레벨이 된 뒤 될 수 없는 것을 이미 청해 봤는지.
    dared: bool,
    /// 바로 한 번 더 보낼 요청. 같은 틱에 두 번 와도 한 번만 되어야 한다.
    again: Option<Wish>,
    ask_at: Instant,
}

impl Pilgrim {
    pub fn new(willing: bool) -> Self {
        Self {
            willing,
            dared: false,
            again: None,
            ask_at: Instant::now(),
        }
    }

    /// 환생하러 마을에 가야 하는지.
    pub fn is_due(&self, scene: Scene<'_>) -> bool {
        let level = scene.own.stats().map(|me| me.level);
        self.willing && level == Some(MAX_LEVEL) && Instant::now() >= self.ask_at
    }

    /// 앞의 요청에 바로 이어 보낼 것. 답을 기다리지 않는다.
    pub fn again(&mut self) -> Option<ClientMsg> {
        self.again.take().map(ask)
    }

    /// 다음 환생 요청. 지금 청할 까닭이 없으면 `None`.
    pub fn next(&mut self, scene: Scene<'_>, rng: &mut SmallRng) -> Option<ClientMsg> {
        let now = Instant::now();
        if !self.willing || now < self.ask_at {
            return None;
        }
        let life = Life {
            level: scene.own.stats()?.level,
            in_town: in_town(scene.confirmed),
            boons: scene.own.boons(),
            items: scene.own.gear().items(),
        };
        self.ask_at = now + Duration::from_secs(rng.random_range(DARE_EVERY));
        let wish = wish(scene, rng)?;
        // 마을 밖이거나 레벨이 낮으면 멀쩡한 소원도 거절당한다.
        if life.level < MAX_LEVEL || !life.in_town {
            self.dared = false;
            return Some(ask(wish));
        }
        if !std::mem::replace(&mut self.dared, true) {
            self.ask_at = now;
            return Some(ask(impossible(scene, rng)?));
        }
        match scene.rules.reborn(wish, &life) {
            Ok(_) => self.again = rng.random::<bool>().then_some(wish),
            Err(_) => self.ask_at = now + AFTER_REFUSAL,
        }
        Some(ask(wish))
    }
}

fn ask(Wish { boon, weapon }: Wish) -> ClientMsg {
    ClientMsg::Rebirth { boon, weapon }
}

/// 네 은혜를 고루 바란다. 무기마다의 것은 주로 손에 든 무기에 걸어 바로 써 본다.
fn wish(scene: Scene<'_>, rng: &mut SmallRng) -> Option<Wish> {
    let hand = scene.own.weapon()?.id;
    let boons = scene.own.boons();
    let wishes = BOONS.map(|boon| {
        let weapon = match boon {
            boon::SLOT | boon::SPEED => 0,
            _ if rng.random_ratio(3, 4) => hand,
            _ => rng.random_range(1..=WEAPON_KINDS),
        };
        Wish { boon, weapon }
    });
    let left = wishes.into_iter();
    left.filter(|&wish| scene.rules.is_left(wish, boons))
        .choose(rng)
}

/// 30레벨이 마을에서 청해도 안 되는 것. 끝에 닿은 은혜가 있으면 그것도 고른다.
fn impossible(scene: Scene<'_>, rng: &mut SmallRng) -> Option<Wish> {
    let wish = |(boon, weapon)| Wish { boon, weapon };
    let boons = scene.own.boons();
    let full = [boon::SLOT, boon::SPEED].map(|boon| wish((boon, 0)));
    let full = full
        .into_iter()
        .filter(|&wish| !scene.rules.is_left(wish, boons));
    let full: Vec<_> = full.collect();
    match full.is_empty() || rng.random() {
        true => NONSENSE.into_iter().map(wish).choose(rng),
        false => full.into_iter().choose(rng),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use protocol::{reject, slot};
    use rand::SeedableRng;

    use super::*;
    use crate::map::Pos;
    use crate::testing::{Fake, first_weapon, stack};

    const GLAIVE: u8 = 1;
    const PLAZA: Pos = (128, 128);
    const FIELD: Pos = (90, 60);

    /// `fake`가 `count`번 청한 것마다 규칙이 셈한 답. 되는 것이면 `Ok`.
    fn answers(fake: &Fake, count: usize, seed: u64) -> Vec<(Wish, Result<(), u8>)> {
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut pilgrim = Pilgrim::new(true);
        let ask = |_| {
            pilgrim.ask_at = Instant::now();
            let asked = pilgrim
                .again()
                .or_else(|| pilgrim.next(fake.scene(), &mut rng));
            let Some(ClientMsg::Rebirth { boon, weapon }) = asked else {
                panic!("환생만 청한다");
            };
            let wish = Wish { boon, weapon };
            let life = Life {
                level: fake.level,
                in_town: in_town(fake.at),
                boons: fake.own.boons(),
                items: &fake.items,
            };
            (wish, fake.scene().rules.reborn(wish, &life).map(|_| ()))
        };
        (0..count).map(ask).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn a_dare_comes_before_the_rebirth_that_every_boon_shares_evenly() {
        let fake = Fake::new(GLAIVE, 30, PLAZA);
        let mut chosen = [0; 4];
        let mut twice = 0;
        for seed in 0..400 {
            let asked = answers(&fake, 3, seed);
            assert_eq!(asked[0].1, Err(reject::NOT_FOUND));
            assert_eq!(asked[1].1, Ok(()));
            chosen[usize::from(asked[1].0.boon) - 1] += 1;
            twice += u32::from(asked[2].0 == asked[1].0);
        }
        assert!(chosen.iter().all(|times| (60..140).contains(times)));
        assert!((150..300).contains(&twice), "절반은 바로 한 번 더: {twice}");
    }

    #[tokio::test(start_paused = true)]
    async fn the_low_and_the_far_ask_in_vain() {
        let young = Fake::new(GLAIVE, 20, PLAZA);
        let far = Fake::new(GLAIVE, 30, FIELD);
        for (fake, code) in [(young, reject::LEVEL_TOO_LOW), (far, reject::OUT_OF_RANGE)] {
            let asked = answers(&fake, 5, 1);
            assert!(asked.iter().all(|(_, answer)| *answer == Err(code)));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_boon_at_its_end_is_only_asked_for_as_a_dare() {
        let mut fake = Fake::new(GLAIVE, 30, PLAZA);
        (fake.boons.slots, fake.boons.speed) = (7, 2);
        fake.greet(&[0; 9]);
        let mut dares = HashSet::new();
        for seed in 0..50 {
            let asked = answers(&fake, 2, seed);
            dares.insert(asked[0].1);
            assert_eq!(asked[1].1, Ok(()));
        }
        let both = [reject::NOT_FOUND, reject::MAX_BOON].map(Err);
        assert_eq!(dares, HashSet::from(both));
    }

    #[tokio::test(start_paused = true)]
    async fn half_of_the_bots_never_ask_and_an_overfull_bag_is_emptied_first() {
        let mut fake = Fake::new(GLAIVE, 30, PLAZA);
        let mut rng = SmallRng::seed_from_u64(1);
        let mut settled = Pilgrim::new(false);
        assert!(!settled.is_due(fake.scene()));
        assert_eq!(settled.next(fake.scene(), &mut rng), None);

        // 낀 것이 모두 3단계라 가방으로 가야 하는데 자리가 없다.
        fake.items = vec![stack(1, first_weapon(GLAIVE) + 4, slot::MAIN)];
        fake.items
            .extend((2..32).map(|uid| stack(uid, 57, slot::BAG)));
        fake.update();
        let mut pilgrim = Pilgrim::new(true);
        assert!(pilgrim.is_due(fake.scene()));
        pilgrim.next(fake.scene(), &mut rng);
        assert!(pilgrim.next(fake.scene(), &mut rng).is_some());
        assert!(!pilgrim.is_due(fake.scene()), "비우고 나서 다시 청한다");
        assert_eq!(pilgrim.next(fake.scene(), &mut rng), None);
        tokio::time::advance(AFTER_REFUSAL).await;
        assert!(pilgrim.is_due(fake.scene()));
    }
}
