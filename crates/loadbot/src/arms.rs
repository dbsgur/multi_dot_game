//! 손에 든 무기로 때리고, 스킬과 물약을 쓰고, 예비 무기로 바꾼다.

use std::collections::HashMap;
use std::time::Duration;

use protocol::ClientMsg;
use rand::RngExt;
use rand::rngs::SmallRng;
use rand::seq::IteratorRandom;
use tokio::time::Instant;

use crate::behavior::Scene;
use crate::map::Pos;
use crate::rules::{
    Aim, EffectKind, HP_POTION, MP_POTION, SWAP, Shape, Skill, TICK_MS, distance, in_town,
};

/// 치유 스킬을 쓰는 체력(%).
const HEAL_BELOW: u8 = 70;
/// 마력을 채우는 스킬을 쓰는 마력(%).
const REFILL_BELOW: u8 = 50;
/// 답이 없는 요청을 다시 해 보기까지.
const RETRY: Duration = Duration::from_secs(1);
/// 싸우던 요청의 거절이 거래의 답과 섞이지 않게 기다리는 시간.
const BEFORE_DEALS: Duration = Duration::from_secs(1);
/// 살피는 간격이 조금 흔들려도 공격 한 번을 통째로 늦추지 않게 이만큼은 일찍 보낸다.
/// 서버가 2틱까지 기다려 준다.
const EARLY: Duration = Duration::from_millis(50);

pub struct Arms {
    /// 전념이 깨져도 다른 무기와 번갈아 싸우는지. 전념을 지키는 봇도 있어야 한다.
    pub swaps: bool,
    /// 방금 쓴 스킬을 재사용 대기 중에 다시 써 보는지. 서버가 정말로 막는지는 이렇게만 안다.
    pub dares: bool,
    /// 그렇게 다시 써 볼 스킬.
    again: Option<u8>,
    /// 맞힐 것이 없을 때 가끔 바라보는 쪽으로 스킬을 쓰는지.
    pub whiffs: bool,
    /// 다음에 그렇게 써 볼 때.
    whiff_at: Instant,
    /// 마지막으로 때린 대상.
    pub engaged: Option<u16>,
    attack_at: Instant,
    /// 어떤 스킬이든 이때부터 쓸 수 있다.
    skill_at: Instant,
    /// 다음에 스스로 무기를 바꿀 때.
    swap_at: Instant,
    /// 스킬, 물약, 무기 교체마다 다시 할 수 있는 때.
    ready: HashMap<u8, Instant>,
    /// 마지막으로 싸움에 쓰는 요청을 보낸 때.
    asked: Option<Instant>,
}

impl Arms {
    pub fn new(rng: &mut SmallRng) -> Self {
        let now = Instant::now();
        Self {
            swaps: rng.random(),
            dares: rng.random_ratio(1, 4),
            again: None,
            whiffs: rng.random_ratio(1, 3),
            whiff_at: now,
            engaged: None,
            attack_at: now,
            skill_at: now,
            swap_at: now,
            ready: HashMap::new(),
            asked: None,
        }
    }

    /// 요청이 받아들여져 `wait` 동안 다시 할 수 없다.
    pub fn accepted(&mut self, id: u8, wait: Duration) {
        self.ready.insert(id, Instant::now() + wait);
    }

    /// 거래나 환생, 차단을 하나 더 해도 되는지. 답이 섞이지 않게 한 번에 하나씩만 한다.
    pub fn can_deal(&self, scene: Scene<'_>) -> bool {
        !scene.own.is_waiting()
            && scene.own.blocks().waiting_since().is_none()
            && self.asked.is_none_or(|at| at.elapsed() >= BEFORE_DEALS)
    }

    fn is_ready(&self, id: u8) -> bool {
        self.ready.get(&id).is_none_or(|&at| Instant::now() >= at)
    }

    /// 체력이나 마력(%)이 `below`보다 낮으면 물약을 마신다.
    pub fn drink(&mut self, scene: Scene<'_>, below: [u8; 2]) -> Option<ClientMsg> {
        let me = scene.own.stats()?;
        let kinds = [
            (HP_POTION, me.hp_potion, me.hp_pct(), below[0]),
            (MP_POTION, me.mp_potion, me.mp_pct(), below[1]),
        ];
        let (id, ..) = kinds
            .into_iter()
            .find(|&(id, left, now, below)| left > 0 && now < below && self.is_ready(id))?;
        self.ready.insert(id, Instant::now() + RETRY);
        Some(ClientMsg::UsePotion {
            kind: id - HP_POTION,
        })
    }

    /// 다른 칸의 무기를 손에 든다.
    pub fn swap(&self, scene: Scene<'_>, rng: &mut SmallRng) -> Option<ClientMsg> {
        self.swap_to(scene, rng, |_| true)
    }

    fn swap_to(
        &self,
        scene: Scene<'_>,
        rng: &mut SmallRng,
        wanted: impl Fn(u8) -> bool,
    ) -> Option<ClientMsg> {
        if scene.own.is_waiting() || !self.is_ready(SWAP) {
            return None;
        }
        let kind = |slot: u8| {
            let stack = scene.own.gear().in_slot(slot)?;
            scene.rules.item(stack.item)?.weapon
        };
        let slots = scene.own.boons().sheaths();
        let slot = slots.filter(|&slot| kind(slot).is_some_and(&wanted));
        Some(ClientMsg::Swap {
            slot: slot.choose(rng)?,
        })
    }

    /// `target`과 싸운다. 아무도 없어도 치유는 한다.
    pub fn fight(
        &mut self,
        scene: Scene<'_>,
        target: Option<(u16, Pos)>,
        rng: &mut SmallRng,
    ) -> Option<ClientMsg> {
        let now = Instant::now();
        // 손에 든 무기가 곧 바뀔 수 있으면 스킬을 고를 수 없다.
        if scene.own.is_waiting() {
            return None;
        }
        let weapon = scene.own.weapon()?;
        let near = target.filter(|&(_, at)| within(scene, at, weapon.range));
        // 전념을 지키는 봇도 여럿을 함께 전념할 수 있으면 그만큼은 번갈아 쓴다.
        let shares = self.swaps || scene.own.boons().slots > 0;
        if shares && near.is_some() && now >= self.swap_at {
            self.swap_at = now + Duration::from_secs(rng.random_range(5..15));
            let wanted = |kind| self.swaps || scene.own.keeps_focus(kind);
            if let Some(swap) = self.swap_to(scene, rng, wanted) {
                return Some(swap);
            }
        }
        if now >= self.skill_at
            && let Some(dare) = self.dare(scene, target)
        {
            self.asked = Some(now);
            return Some(dare);
        }
        if now >= self.skill_at
            && let Some((skill, on)) = self.useful_skill(scene, target, weapon.range)
        {
            self.again = self.dares.then_some(skill);
            let rest = Duration::from_millis(scene.rules.weapons.skill_rest_ms.into());
            self.ready.insert(skill, now + RETRY);
            self.skill_at = now + rest;
            self.attack_at = self.attack_at.max(now + rest);
            self.asked = Some(now);
            if let Some((id, _)) = target {
                self.engaged = Some(id);
            }
            return Some(ClientMsg::Skill { skill, target: on });
        }
        if near.is_none()
            && let Some(skill) = self.whiff(scene, rng)
        {
            return Some(ClientMsg::Skill { skill, target: 0 });
        }
        let (target, _) = near?;
        if now + EARLY < self.attack_at {
            return None;
        }
        let every = Duration::from_millis(u64::from(weapon.attack_ticks * TICK_MS));
        self.attack_at = self.attack_at.max(now) + every;
        (self.asked, self.engaged) = (Some(now), Some(target));
        Some(ClientMsg::Attack { target })
    }

    /// 닿는 상대가 없을 때 가끔, 적에게 쓰는 스킬을 대상 없이 바라보는 쪽으로 쓴다. 필살기는 아낀다.
    /// 서 있을 때만 쓴다. 걷는 중에는 서버가 아는 자리에서 어디에 떨어질지 모른다.
    fn whiff(&mut self, scene: Scene<'_>, rng: &mut SmallRng) -> Option<u8> {
        let now = Instant::now();
        let still = scene.at == scene.confirmed && !in_town(scene.at);
        if !self.whiffs || !still || now < self.skill_at.max(self.whiff_at) {
            return None;
        }
        let (me, weapon) = (scene.own.stats()?, scene.own.weapon()?);
        let open = scene
            .rules
            .open_skills(weapon.id, me.level, scene.own.focus());
        let fits =
            |skill: &&Skill| skill.aim == Aim::Enemy && !skill.is_ultimate() && skill.mp <= me.mp;
        let ready = open.into_iter().filter(fits);
        let skill = ready
            .filter(|skill| self.is_ready(skill.id))
            .choose(rng)?
            .id;
        let rest = Duration::from_millis(scene.rules.weapons.skill_rest_ms.into());
        self.whiff_at = now + Duration::from_secs(rng.random_range(5..20));
        self.ready.insert(skill, now + RETRY);
        self.skill_at = now + rest;
        self.attack_at = self.attack_at.max(now + rest);
        self.asked = Some(now);
        Some(skill)
    }

    /// 방금 쓴 스킬을 재사용 대기 중에 한 번 더 쓴다. 대기만 아니면 받아들여질 때만 해 본다.
    fn dare(&mut self, scene: Scene<'_>, target: Option<(u16, Pos)>) -> Option<ClientMsg> {
        let skill = scene.rules.skill(self.again.take()?)?;
        let (me, weapon) = (scene.own.stats()?, scene.own.weapon()?);
        let held = skill.weapon == weapon.id && skill.mp <= me.mp && !self.is_ready(skill.id);
        let target = aim(skill, scene, target, weapon.range).filter(|_| held)?;
        let skill = skill.id;
        Some(ClientMsg::Skill { skill, target })
    }

    /// 지금 쓸 수 있고 쓸모도 있는 스킬과 그 대상.
    fn useful_skill(
        &self,
        scene: Scene<'_>,
        target: Option<(u16, Pos)>,
        reach: u8,
    ) -> Option<(u8, u16)> {
        let (me, weapon) = (scene.own.stats()?, scene.own.weapon()?);
        let focus = scene.own.focus();
        let mut open = scene.rules.open_skills(weapon.id, me.level, focus);
        open.sort_by_key(|skill| !skill.is_ultimate());
        open.into_iter()
            .filter(|skill| skill.mp <= me.mp && self.is_ready(skill.id))
            .find_map(|skill| Some((skill.id, aim(skill, scene, target, reach)?)))
    }
}

/// 지금 쓸모 있는 스킬이면 `Skill`에 담을 대상.
fn aim(skill: &Skill, scene: Scene<'_>, target: Option<(u16, Pos)>, reach: u8) -> Option<u16> {
    let kinds = || skill.effects.iter().map(|effect| effect.kind);
    let mends = |kind| matches!(kind, EffectKind::Heal | EffectKind::Regen);
    if skill.power == 0.0 && kinds().next().is_some() && kinds().all(mends) {
        let far = match skill.aim {
            Aim::Ally => skill.range,
            _ => skill.size,
        };
        let (id, hp_pct) = weakest(scene, far)?;
        return (hp_pct < HEAL_BELOW).then_some(id);
    }
    if skill.has(EffectKind::Mana) {
        return (scene.own.stats()?.mp_pct() < REFILL_BELOW).then_some(0);
    }
    let (target, at) = target?;
    if skill.moves() {
        // 걸어온 쪽을 보고 있으므로, 아직 먼 상대에게는 다가가고 붙은 상대에게서는 물러난다.
        let wanted = match skill.shape {
            Shape::Backstep => within(scene, at, 1),
            _ => !within(scene, at, reach.saturating_add(skill.size)),
        };
        return wanted.then_some(0);
    }
    let useful = match skill.aim {
        Aim::Enemy => return within(scene, at, skill.range).then_some(target),
        // 걷는 중이면 서버가 아는 자리에서도 닿아야 한다.
        _ if skill.is_hostile() => [scene.at, scene.confirmed]
            .iter()
            .all(|&me| skill.reaches(me, me, at, 0)),
        _ => {
            let tick = scene.view.tick();
            let mut statuses = kinds().filter_map(EffectKind::status);
            within(scene, at, reach) && !statuses.any(|status| scene.own.has(status, tick))
        }
    };
    useful.then_some(0)
}

/// 나와 `far`칸 안의 사람들 가운데 체력 비율이 가장 낮은 사람과 그 비율.
fn weakest(scene: Scene<'_>, far: u8) -> Option<(u16, u8)> {
    let me = (scene.view.self_id()?, scene.own.stats()?.hp_pct());
    let near = scene
        .view
        .neighbors()
        .filter(|other| within(scene, other.at, far))
        .map(|other| (other.id, other.hp_pct));
    near.chain([me]).min_by_key(|&(_, hp_pct)| hp_pct)
}

/// 걷는 중이면 서버가 아는 자리에서도 닿아야 한다.
fn within(scene: Scene<'_>, at: Pos, range: u8) -> bool {
    distance(scene.at, at).max(distance(scene.confirmed, at)) <= range
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use protocol::{ServerMsg, slot, status};
    use rand::SeedableRng;

    use super::*;
    use crate::testing::{Fake, ME, first_weapon, stack};

    const GLAIVE: u8 = 1;
    const GREAT_SHIELD: u8 = 4;
    const STAFF: u8 = 6;
    const BOW: u8 = 7;
    const ORB: u8 = 8;
    const BEADS: u8 = 9;
    const WOODEN_KATANA: u8 = 7;
    const FIELD: Pos = (90, 60);
    const FOE: Option<(u16, Pos)> = Some((9, (91, 60)));

    struct Fighter {
        fake: Fake,
        arms: Arms,
        rng: SmallRng,
    }

    impl Fighter {
        fn new(weapon: u8, level: u8) -> Self {
            let mut rng = SmallRng::seed_from_u64(1);
            let mut arms = Arms::new(&mut rng);
            (arms.swaps, arms.dares, arms.whiffs) = (false, false, false);
            Self {
                fake: Fake::new(weapon, level, FIELD),
                arms,
                rng,
            }
        }

        fn act(&mut self, target: Option<(u16, Pos)>) -> Option<ClientMsg> {
            let act = self.arms.fight(self.fake.scene(), target, &mut self.rng)?;
            self.fake.own.asked(&act);
            Some(act)
        }

        /// 다음에 바꿔 들려고 고르는 칸들. 바꿔 주지는 않는다.
        async fn sheaths_drawn(&mut self) -> HashSet<u8> {
            let mut drawn = HashSet::new();
            for _ in 0..40 {
                tokio::time::advance(Duration::from_secs(15)).await;
                if let Some(ClientMsg::Swap { slot }) = self.act(FOE) {
                    drawn.insert(slot);
                    self.fake.own.give_up_waiting(Instant::now() + RETRY);
                }
            }
            drawn
        }

        /// 스킬을 쓸 때마다 받아들여졌다고 하고 `count`번까지 쓴 스킬과 그 대상.
        async fn skills(&mut self, count: usize, target: Option<(u16, Pos)>) -> Vec<(u8, u16)> {
            let mut used = Vec::new();
            for _ in 0..count {
                if let Some(ClientMsg::Skill { skill, target }) = self.act(target) {
                    used.push((skill, target));
                    self.arms.accepted(skill, Duration::from_secs(60));
                }
                tokio::time::advance(Duration::from_millis(700)).await;
            }
            used
        }
    }

    fn skill(skill: u8, target: u16) -> Option<ClientMsg> {
        Some(ClientMsg::Skill { skill, target })
    }

    #[tokio::test(start_paused = true)]
    async fn attacks_as_often_as_the_weapon_allows() {
        let mut me = Fighter::new(GLAIVE, 1);
        me.fake.mana = 0.0;
        me.fake.update();
        let mut attacks = 0;
        for _ in 0..110 {
            attacks += u32::from(me.act(FOE) == Some(ClientMsg::Attack { target: 9 }));
            tokio::time::advance(Duration::from_millis(100)).await;
        }
        assert_eq!(attacks, 10, "11초 동안 1.1초에 한 번");
        assert_eq!(me.act(Some((9, (93, 60)))), None, "닿지 않는다");
    }

    #[tokio::test(start_paused = true)]
    async fn skills_come_first_and_wait_for_their_cooldown() {
        let mut me = Fighter::new(STAFF, 1);
        assert_eq!(me.act(FOE), skill(41, 9));
        me.arms.accepted(41, Duration::from_secs(4));
        assert_eq!(me.act(FOE), None, "스킬을 쓰면 잠시 쉰다");
        tokio::time::advance(Duration::from_millis(700)).await;
        assert_eq!(me.act(FOE), skill(42, 9));
        me.arms.accepted(42, Duration::from_secs(5));
        tokio::time::advance(Duration::from_millis(700)).await;
        assert_eq!(me.act(FOE), Some(ClientMsg::Attack { target: 9 }));
        tokio::time::advance(Duration::from_secs(3)).await;
        assert_eq!(me.act(FOE), skill(41, 9));
    }

    #[tokio::test(start_paused = true)]
    async fn with_nobody_in_reach_some_cast_ahead_now_and_then() {
        let mut me = Fighter::new(STAFF, 1);
        assert_eq!(me.act(None), None);
        me.arms.whiffs = true;
        // 화염구나 얼음 화살을 대상 없이 쓴다. 자리만 옮기는 것은 이렇게 쓰지 않는다.
        let cast = me.act(None);
        let aired = |cast: &Option<ClientMsg>| {
            let open = Some(ClientMsg::Skill {
                skill: 41,
                target: 0,
            });
            *cast == open || *cast == skill(42, 0)
        };
        assert!(aired(&cast), "{cast:?}");
        tokio::time::advance(Duration::from_secs(4)).await;
        assert_eq!(me.act(None), None, "한동안은 다시 쓰지 않는다");
        tokio::time::advance(Duration::from_secs(20)).await;
        assert!(aired(&me.act(None)));
        // 닿는 상대가 있으면 그 상대에게 쓴다.
        tokio::time::advance(Duration::from_secs(30)).await;
        assert!(matches!(
            me.act(FOE),
            Some(ClientMsg::Skill { target: 9, .. })
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn the_daring_ask_once_more_before_the_cooldown_ends() {
        let mut me = Fighter::new(STAFF, 1);
        me.arms.dares = true;
        assert_eq!(me.act(FOE), skill(41, 9));
        me.arms.accepted(41, Duration::from_secs(4));
        assert_eq!(me.act(FOE), None, "다른 스킬도 못 쓰는 때는 기다린다");
        tokio::time::advance(Duration::from_millis(700)).await;
        assert_eq!(me.act(FOE), skill(41, 9));
        assert!(!me.arms.can_deal(me.fake.scene()), "거절이 올 것이다");
        assert_eq!(me.act(FOE), skill(42, 9), "거절되므로 쉬지 않는다");
    }

    #[tokio::test(start_paused = true)]
    async fn skills_open_with_level_and_focus() {
        let ids = |used: Vec<(u8, u16)>| used.iter().map(|&(id, _)| id).collect::<Vec<_>>();
        assert_eq!(ids(Fighter::new(GLAIVE, 1).skills(9, FOE).await), [1, 2]);
        let mut master = Fighter::new(GLAIVE, 30);
        assert_eq!(ids(master.skills(9, FOE).await), [1, 2, 3, 4, 5]);
        let mut master = Fighter::new(GLAIVE, 30);
        let mut focus = [0; 9];
        focus[0] = 3;
        master.fake.greet(&focus);
        assert_eq!(ids(master.skills(9, FOE).await), [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[tokio::test(start_paused = true)]
    async fn blessings_are_not_renewed_while_they_last() {
        let mut me = Fighter::new(GREAT_SHIELD, 10);
        me.fake.frame(&[
            ServerMsg::SkillFx {
                src: ME,
                skill: 27,
                x: 90,
                y: 60,
            },
            ServerMsg::Status {
                id: ME,
                status: status::DEF_UP,
                value: 50,
                ms: 8000,
                src: ME,
            },
        ]);
        assert_eq!(me.skills(5, FOE).await, [(25, 9), (26, 0)]);
        me.fake.tick += 80;
        me.fake.update();
        assert_eq!(me.skills(5, FOE).await, [(27, 0)]);
        assert_eq!(me.skills(5, None).await, [], "싸울 때만 쓴다");
    }

    #[tokio::test(start_paused = true)]
    async fn beads_heal_the_weakest_even_without_a_foe() {
        let mut me = Fighter::new(BEADS, 1);
        assert_eq!(me.act(None), None);
        me.fake.neighbor(5, (92, 60), 40);
        me.fake.neighbor(6, (99, 60), 10);
        assert_eq!(me.act(None), skill(65, 5), "6은 너무 멀다");
        let mut me = Fighter::new(BEADS, 1);
        me.fake.hurt(0.5);
        assert_eq!(me.act(None), skill(65, ME));
    }

    #[tokio::test(start_paused = true)]
    async fn an_orb_helps_and_hinders() {
        let mut me = Fighter::new(ORB, 10);
        assert_eq!(me.skills(5, FOE).await, [(57, 0), (58, 9), (59, 0)]);
    }

    #[tokio::test(start_paused = true)]
    async fn the_hand_changes_before_anything_else_is_chosen() {
        let mut me = Fighter::new(GLAIVE, 1);
        me.arms.swaps = true;
        me.fake.items.push(stack(2, WOODEN_KATANA, slot::SPARE));
        me.fake.update();
        assert_eq!(me.act(FOE), Some(ClientMsg::Swap { slot: slot::SPARE }));
        assert_eq!(me.act(FOE), None, "답을 기다린다");
        me.fake.turn(slot::SPARE);
        me.arms.accepted(SWAP, Duration::from_millis(1500));
        assert_eq!(me.act(FOE), skill(9, 9));
        assert!(!me.arms.can_deal(me.fake.scene()), "공격의 답이 아직이다");
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(me.arms.can_deal(me.fake.scene()));
        tokio::time::advance(Duration::from_secs(15)).await;
        assert_eq!(me.act(FOE), Some(ClientMsg::Swap { slot: slot::SPARE }));
    }

    #[tokio::test(start_paused = true)]
    async fn a_keeper_of_focus_draws_only_what_it_may_practice_together() {
        let drawn = async |slots, band, swaps| {
            let mut me = Fighter::new(GLAIVE, 10);
            (me.arms.swaps, me.fake.boons.slots) = (swaps, slots);
            me.fake.items.extend([
                stack(2, WOODEN_KATANA, slot::SPARE),
                stack(3, first_weapon(ORB), slot::EXTRA),
            ]);
            me.fake.greet(&[0; 9]);
            me.fake.frame(&[ServerMsg::Focus {
                counts: vec![0; 9],
                band,
            }]);
            me.sheaths_drawn().await
        };
        let both = HashSet::from([slot::SPARE, slot::EXTRA]);
        let [glaive, katana] = [1, 2];
        assert_eq!(drawn(0, glaive, false).await, HashSet::new());
        assert_eq!(drawn(1, glaive, false).await, both, "하나 더 할 수 있다");
        let two = drawn(1, glaive | katana, false).await;
        assert_eq!(two, HashSet::from([slot::SPARE]), "셋째는 전념을 깬다");
        assert_eq!(drawn(1, glaive | katana, true).await, both);
    }

    #[tokio::test(start_paused = true)]
    async fn an_ultimate_comes_first_as_soon_as_a_foe_is_on_the_screen() {
        for (weapon, ultimate, near, far) in [
            (GLAIVE, 73, (122, 76), (123, 60)),
            (ORB, 80, (58, 44), (90, 77)),
            (BEADS, 81, (98, 68), (99, 60)),
        ] {
            let mut focus = [0; 9];
            focus[usize::from(weapon) - 1] = 6;
            let cast = |at| {
                let mut me = Fighter::new(weapon, 1);
                me.fake.greet(&focus);
                me.act(Some((9, at)))
            };
            assert_eq!(cast(near), skill(ultimate, 0));
            // 화면 밖이면 필살기는 아끼고, 이동 스킬로 다가간다.
            assert_eq!(cast(far), skill(81 + weapon, 0));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_move_closes_in_on_a_far_foe_and_a_bow_backs_away_from_a_near_one() {
        // 언월도는 두 칸까지 닿고 질풍보는 네 칸을 간다. 여섯 칸 안이면 걸어간다.
        let glaive = |at| Fighter::new(GLAIVE, 1).act(Some((9, at)));
        assert_eq!(glaive((97, 60)), skill(82, 0));
        assert_eq!(glaive((96, 60)), None, "걸어가면 된다");
        assert_eq!(glaive((92, 60)), skill(1, 9), "닿으면 싸운다");
        let mut me = Fighter::new(GLAIVE, 1);
        assert_eq!(me.skills(3, Some((9, (99, 60)))).await, [(82, 0)]);
        assert_eq!(me.skills(3, None).await, [], "상대가 없으면 쓰지 않는다");

        // 활은 붙은 상대에게서 물러난다. 먼저 쓸 수 있는 것부터 쓰므로 조준 사격 다음이다.
        let mut bow = Fighter::new(BOW, 1);
        assert_eq!(bow.skills(3, FOE).await, [(49, 9), (50, 9), (88, 0)]);
        let mut bow = Fighter::new(BOW, 1);
        let apart = Some((9, (93, 60)));
        assert_eq!(bow.skills(3, apart).await, [(49, 9), (50, 9)]);
    }

    #[tokio::test(start_paused = true)]
    async fn potions_are_for_the_weak_and_have_their_own_wait() {
        let mut me = Fighter::new(GLAIVE, 1);
        let drink = |me: &mut Fighter| me.arms.drink(me.fake.scene(), [40, 25]);
        (me.fake.health, me.fake.mana) = (0.3, 0.1);
        me.fake.update();
        assert_eq!(drink(&mut me), None, "가진 것이 없다");
        me.fake.potions = [1, 1];
        me.fake.update();
        assert_eq!(drink(&mut me), Some(ClientMsg::UsePotion { kind: 0 }));
        me.arms.accepted(HP_POTION, Duration::from_secs(8));
        assert_eq!(drink(&mut me), Some(ClientMsg::UsePotion { kind: 1 }));
        me.arms.accepted(MP_POTION, Duration::from_secs(8));
        assert_eq!(drink(&mut me), None);
        tokio::time::advance(Duration::from_secs(8)).await;
        assert_eq!(drink(&mut me), Some(ClientMsg::UsePotion { kind: 0 }));
    }
}
