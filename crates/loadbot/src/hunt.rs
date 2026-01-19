//! 사냥하는 봇의 판단. 브라우저처럼 화면에 보이는 것과 내게 온 숫자만 쓴다.

use std::time::Duration;

use protocol::{ClientMsg, reject};
use rand::RngExt;
use rand::rngs::SmallRng;
use rand::seq::IndexedRandom;
use tokio::time::Instant;

use crate::behavior::Scene;
use crate::check::OwnStats;
use crate::map::Pos;
use crate::rules::{Aim, Skill, TICK_MS, distance, in_town, zone_at};

/// 달아나던 봇이 다시 싸우러 가는 체력(%).
const RESTED: u8 = 90;
/// 회복 스킬을 쓰는 체력(%).
const HEAL_BELOW: u8 = 70;
/// 때릴 수 없다고 거절당한 몬스터를 다시 노리기까지. 자기 자리로 돌아가는 중일 수 있다.
const GIVE_UP: Duration = Duration::from_secs(5);
/// 스킬을 쓴 뒤 기본 공격과 다음 스킬까지 쉬는 시간. 그 사이 남은 마력도 새로 받는다.
const AFTER_SKILL: Duration = Duration::from_millis(500);
/// 답이 없는 스킬을 다시 써 보기까지.
const RETRY_SKILL: Duration = Duration::from_secs(1);
/// 살피는 간격이 조금 흔들려도 공격 한 번을 통째로 늦추지 않게 이만큼은 일찍 보낸다.
/// 서버가 2틱까지 기다려 준다.
const EARLY: Duration = Duration::from_millis(50);

pub struct Hunter {
    rng: SmallRng,
    /// 체력(%)이 이보다 낮으면 마을로 달아난다. 0이면 죽을 때까지 싸운다.
    flee_below: u8,
    fleeing: bool,
    target: Option<u16>,
    /// 마지막으로 때린 몬스터.
    engaged: Option<u16>,
    /// 때리지 못한 몬스터와 다시 노려도 되는 때.
    avoid: Option<(u16, Instant)>,
    /// 다음에 갈 방향이 맨 뒤에 있다.
    path: Vec<u8>,
    /// `path`가 끝나는 곳.
    goal: Pos,
    attack_at: Instant,
    /// 어떤 스킬이든 이때부터 쓸 수 있다.
    skill_at: Instant,
    ready_at: [Instant; 3],
}

impl Hunter {
    pub fn new(mut rng: SmallRng) -> Self {
        let now = Instant::now();
        // 셋 중 하나는 물러설 줄 모르게 해서 죽고 부활하는 일도 꾸준히 생기게 한다.
        let flee_below = if rng.random_ratio(1, 3) {
            0
        } else {
            rng.random_range(20..=45)
        };
        Self {
            rng,
            flee_below,
            fleeing: false,
            target: None,
            engaged: None,
            avoid: None,
            path: Vec::new(),
            goal: (0, 0),
            attack_at: now,
            skill_at: now,
            ready_at: [now; 3],
        }
    }

    pub fn forget_path(&mut self) {
        self.path.clear();
    }

    /// 나를 때린 몬스터. 노리던 상대와 아직 싸우기 전이면 이쪽부터 맞선다.
    pub fn hurt_by(&mut self, monster: u16) {
        if self.target.is_none() || self.target != self.engaged {
            self.target = Some(monster);
        }
    }

    pub fn rejected(&mut self, code: u8) {
        if code == reject::NOT_FOUND
            && let Some(target) = self.engaged
        {
            self.give_up(target);
        }
    }

    pub fn skill_accepted(&mut self, slot: u8, cooldown: Duration) {
        if let Some(ready_at) = self.ready_at.get_mut(usize::from(slot)) {
            *ready_at = Instant::now() + cooldown;
        }
    }

    pub fn next_dir(&mut self, scene: Scene<'_>) -> Option<u8> {
        let me = scene.vitals.stats()?;
        if self.is_fleeing(me) {
            if in_town(scene.at) {
                return None;
            }
            return self.roam(scene, in_town);
        }
        let job = scene.rules.job(scene.vitals.job_id())?;
        if let Some((target, at)) = self.pick_target(me.level, scene) {
            if !in_town(scene.at) && distance(scene.at, at) <= job.range {
                return None;
            }
            let dir = self.walk_to(at, scene);
            if dir.is_none() {
                self.give_up(target);
            }
            return dir;
        }
        // 보이는 것이 없으면 그런 몬스터가 사는 구역을 돌아다닌다.
        let prey = scene.rules.prey(job, me.level).choose(&mut self.rng)?;
        self.roam(scene, |pos| zone_at(pos) == prey.zone)
    }

    pub fn next_blow(&mut self, scene: Scene<'_>) -> Option<ClientMsg> {
        let me = scene.vitals.stats()?;
        let job = scene.rules.job(scene.vitals.job_id())?;
        let now = Instant::now();
        let fleeing = self.is_fleeing(me);
        let target = self
            .pick_target(me.level, scene)
            .filter(|_| !fleeing && !in_town(scene.at) && !in_town(scene.confirmed));

        if now >= self.skill_at {
            let useful = scene.rules.skills(scene.vitals.job_id()).find_map(|skill| {
                let ready = now >= self.ready_at[usize::from(skill.slot)]
                    && skill.level <= me.level
                    && skill.mp <= me.mp;
                let target = aim(skill, me, job.range, target, scene).filter(|_| ready)?;
                Some((skill.slot, target))
            });
            if let Some((slot, target)) = useful {
                self.ready_at[usize::from(slot)] = now + RETRY_SKILL;
                self.skill_at = now + AFTER_SKILL;
                self.attack_at = self.attack_at.max(now + AFTER_SKILL);
                if target != 0 {
                    self.engaged = Some(target);
                }
                return Some(ClientMsg::Skill { slot, target });
            }
        }
        let (target, _) = target.filter(|&(_, at)| within(scene, at, job.range))?;
        if now + EARLY < self.attack_at {
            return None;
        }
        let every = Duration::from_millis(u64::from(job.attack_ticks * TICK_MS));
        self.attack_at = self.attack_at.max(now) + every;
        self.engaged = Some(target);
        Some(ClientMsg::Attack { target })
    }

    fn is_fleeing(&mut self, me: &OwnStats) -> bool {
        let limit = if self.fleeing {
            RESTED
        } else {
            self.flee_below
        };
        let fleeing = me.hp_pct() < limit;
        if fleeing != self.fleeing {
            self.fleeing = fleeing;
            self.target = None;
            self.path.clear();
        }
        fleeing
    }

    /// 싸우던 상대가 아직 보이면 그대로, 아니면 알맞은 것 중 가장 가까운 것.
    fn pick_target(&mut self, level: u8, scene: Scene<'_>) -> Option<(u16, Pos)> {
        let now = Instant::now();
        let avoid = self
            .avoid
            .filter(|&(_, until)| now < until)
            .map(|(id, _)| id);
        let kept = self.target.filter(|&id| Some(id) != avoid);
        let current = kept.and_then(|id| scene.view.monster_at(id).map(|at| (id, at)));
        let picked = current.or_else(|| {
            let job = scene.rules.job(scene.vitals.job_id())?;
            let prey = scene.rules.prey(job, level);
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

    fn give_up(&mut self, monster: u16) {
        self.avoid = Some((monster, Instant::now() + GIVE_UP));
        self.target.take_if(|target| *target == monster);
    }

    /// 가던 길이 끝났으면 `wanted`인 칸 중 하나를 새로 골라 간다.
    fn roam(&mut self, scene: Scene<'_>, wanted: impl Fn(Pos) -> bool) -> Option<u8> {
        let goal = if self.path.is_empty() {
            scene.map.random_walkable(&mut self.rng, wanted)
        } else {
            self.goal
        };
        self.walk_to(goal, scene)
    }

    fn walk_to(&mut self, goal: Pos, scene: Scene<'_>) -> Option<u8> {
        if self.path.is_empty() || self.goal != goal {
            self.path = scene.map.path(scene.at, goal, &mut self.rng)?;
            self.goal = goal;
        }
        self.path.pop()
    }
}

/// 지금 쓸모 있는 스킬이면 `Skill`에 담을 대상.
fn aim(
    skill: &Skill,
    me: &OwnStats,
    reach: u8,
    target: Option<(u16, Pos)>,
    scene: Scene<'_>,
) -> Option<u16> {
    if skill.heal.is_some() {
        return (me.hp_pct() < HEAL_BELOW).then_some(0);
    }
    let (target, at) = target?;
    match skill.aim {
        Aim::Enemy => within(scene, at, skill.range).then_some(target),
        Aim::Myself if skill.power > 0.0 => within(scene, at, skill.radius).then_some(0),
        Aim::Myself => within(scene, at, reach).then_some(0),
    }
}

/// 걷는 중이면 서버가 아는 자리에서도 닿아야 한다.
fn within(scene: Scene<'_>, at: Pos, range: u8) -> bool {
    distance(scene.at, at).max(distance(scene.confirmed, at)) <= range
}

#[cfg(test)]
mod tests {
    use protocol::ServerMsg;
    use rand::SeedableRng;

    use super::*;
    use crate::check::{View, Vitals};
    use crate::map::tests::split_map;
    use crate::map::{Map, step};
    use crate::rules::{exp_need, tests::RULES};

    const ME: u16 = 1;
    const SWORDSMAN: u8 = 0;
    const MAGE: u8 = 1;
    /// 2레벨과 28레벨 몬스터.
    const INK_DROP: u8 = 1;
    const EBONY_TIGER: u8 = 9;

    /// 봇에게 필요한 만큼만 흉내 낸 서버. 모든 걸음이 바로 받아들여진다.
    struct Fake {
        map: Map,
        view: View<'static>,
        vitals: Vitals<'static>,
        hunter: Hunter,
        tick: u32,
        job: u8,
        level: u8,
        at: Pos,
    }

    impl Fake {
        fn new(job: u8, level: u8, at: Pos) -> Self {
            let mut fake = Self {
                map: split_map(),
                view: View::new(&RULES, false),
                vitals: Vitals::new(&RULES),
                hunter: Hunter::new(SmallRng::seed_from_u64(1)),
                tick: 0,
                job,
                level,
                at,
            };
            fake.hunter.flee_below = 30;
            let welcome = ServerMsg::Welcome {
                version: 1,
                self_id: ME,
                map_hash: 0,
                x: at.0,
                y: at.1,
                dir: 0,
                job,
                guest: true,
                admin: false,
                name: "나".into(),
            };
            let stats = fake.stats(1.0);
            fake.tell(&[welcome, stats]);
            fake
        }

        fn stats(&self, health: f64) -> ServerMsg {
            let ability = RULES.job(self.job).unwrap().ability(self.level);
            ServerMsg::Stats {
                level: self.level,
                exp: 0,
                exp_need: exp_need(self.level),
                hp: (f64::from(ability.max_hp) * health) as u16,
                max_hp: ability.max_hp,
                mp: ability.max_mp,
                max_mp: ability.max_mp,
                atk: ability.atk,
                def: ability.def,
                gold: 0,
                hp_potion: 0,
                mp_potion: 0,
            }
        }

        fn tell(&mut self, msgs: &[ServerMsg]) {
            self.tick += 1;
            self.view.reliable(self.tick, msgs, &mut Vec::new());
            self.vitals.frame(self.tick, msgs, &mut Vec::new());
        }

        fn health(&mut self, health: f64) {
            let stats = self.stats(health);
            self.tell(&[stats]);
        }

        fn monster(&mut self, id: u16, kind: u8, (x, y): Pos) {
            self.tell(&[ServerMsg::EnterMonster {
                id,
                kind,
                x,
                y,
                dir: 0,
                hp_pct: 100,
            }]);
        }

        fn walk(&mut self) -> bool {
            let scene = Scene {
                rules: &RULES,
                map: &self.map,
                view: &self.view,
                vitals: &self.vitals,
                at: self.at,
                confirmed: self.at,
            };
            let Some(dir) = self.hunter.next_dir(scene) else {
                return false;
            };
            self.at = step(self.at, dir).unwrap();
            assert!(self.map.is_walkable(self.at));
            true
        }

        fn blow(&mut self) -> Option<ClientMsg> {
            self.hunter.next_blow(Scene {
                rules: &RULES,
                map: &self.map,
                view: &self.view,
                vitals: &self.vitals,
                at: self.at,
                confirmed: self.at,
            })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn walks_around_the_wall_until_the_monster_is_within_reach() {
        for (job, reach) in [(SWORDSMAN, 1), (MAGE, 5)] {
            // 벽 너머에 있고 틈은 (100, 200)뿐이다.
            let mut fake = Fake::new(job, 1, (90, 196));
            fake.monster(9, INK_DROP, (110, 196));
            fake.monster(8, EBONY_TIGER, (90, 198));
            let mut steps = 0;
            while fake.walk() {
                steps += 1;
            }
            assert_eq!(distance(fake.at, (110, 196)), reach);
            assert!(steps >= 19, "{steps}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn attacks_as_often_as_the_job_allows() {
        let mut fake = Fake::new(SWORDSMAN, 1, (90, 60));
        fake.monster(9, INK_DROP, (91, 61));
        fake.hunter.ready_at[0] += Duration::from_secs(60);
        let mut attacks = 0;
        for _ in 0..100 {
            attacks += u32::from(fake.blow() == Some(ClientMsg::Attack { target: 9 }));
            tokio::time::advance(Duration::from_millis(100)).await;
        }
        assert_eq!(attacks, 10, "10초 동안 1초에 한 번");
    }

    #[tokio::test(start_paused = true)]
    async fn skills_come_first_and_wait_for_their_cooldown() {
        let mut fake = Fake::new(MAGE, 5, (90, 60));
        fake.monster(9, INK_DROP, (94, 60));
        let fireball = Some(ClientMsg::Skill { slot: 0, target: 9 });
        let frost = Some(ClientMsg::Skill { slot: 1, target: 9 });
        assert_eq!(fake.blow(), fireball);
        fake.hunter.skill_accepted(0, Duration::from_secs(4));
        assert_eq!(fake.blow(), None, "스킬을 쓰면 잠시 쉰다");
        tokio::time::advance(Duration::from_millis(500)).await;
        assert_eq!(fake.blow(), frost);
        fake.hunter.skill_accepted(1, Duration::from_secs(10));
        tokio::time::advance(Duration::from_millis(500)).await;
        assert_eq!(fake.blow(), Some(ClientMsg::Attack { target: 9 }));
        tokio::time::advance(Duration::from_secs(3)).await;
        assert_eq!(fake.blow(), fireball);
    }

    #[tokio::test(start_paused = true)]
    async fn skills_need_the_level_and_a_reason() {
        let used = |job, level, health: f64| {
            let mut fake = Fake::new(job, level, (90, 60));
            fake.monster(9, INK_DROP, (91, 60));
            fake.health(health);
            fake.hunter.target = Some(9);
            let mut slots = Vec::new();
            for slot in 0..3 {
                fake.hunter.skill_at = Instant::now();
                match fake.blow() {
                    Some(ClientMsg::Skill { slot, .. }) => slots.push(slot),
                    _ => assert!(slot > 0),
                }
            }
            slots
        };
        assert_eq!(used(SWORDSMAN, 4, 1.0), [0]);
        assert_eq!(used(SWORDSMAN, 12, 1.0), [0, 1, 2]);
        assert_eq!(used(MAGE, 12, 1.0), [0, 1]);
        assert_eq!(used(MAGE, 12, 0.6), [0, 1, 2]);
    }

    #[tokio::test(start_paused = true)]
    async fn runs_to_town_when_weak_and_returns_when_rested() {
        let mut fake = Fake::new(SWORDSMAN, 1, (102, 120));
        fake.monster(9, INK_DROP, (101, 120));
        assert!(!fake.walk());
        fake.health(0.2);
        assert_eq!(fake.blow(), None);
        while fake.walk() {}
        assert!(in_town(fake.at));
        fake.health(0.8);
        assert!(!fake.walk(), "아직 쉰다");
        fake.health(0.95);
        assert!(fake.walk());
        while fake.walk() {}
        assert!(!in_town(fake.at));
        assert!(fake.blow().is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn never_attacks_from_inside_the_town() {
        let mut fake = Fake::new(SWORDSMAN, 1, (104, 120));
        fake.monster(9, INK_DROP, (103, 120));
        assert_eq!(fake.blow(), None);
        assert!(fake.walk(), "문밖으로 나가서 싸운다");
    }

    #[tokio::test(start_paused = true)]
    async fn an_untouchable_monster_is_left_alone_for_a_while() {
        let mut fake = Fake::new(MAGE, 1, (90, 60));
        fake.hunter.ready_at[0] += Duration::from_secs(60);
        fake.monster(9, INK_DROP, (91, 60));
        fake.monster(10, INK_DROP, (94, 60));
        assert_eq!(fake.blow(), Some(ClientMsg::Attack { target: 9 }));
        fake.hunter.rejected(reject::NOT_FOUND);
        tokio::time::advance(Duration::from_secs(2)).await;
        assert_eq!(fake.blow(), Some(ClientMsg::Attack { target: 10 }));
    }

    #[tokio::test(start_paused = true)]
    async fn turns_on_the_attacker_before_reaching_the_target() {
        let mut fake = Fake::new(SWORDSMAN, 1, (90, 60));
        fake.monster(9, INK_DROP, (96, 60));
        fake.walk();
        fake.monster(8, EBONY_TIGER, (91, 61));
        fake.hunter.hurt_by(8);
        fake.hunter.ready_at[0] += Duration::from_secs(60);
        assert_eq!(fake.blow(), Some(ClientMsg::Attack { target: 8 }));
        fake.hunter.hurt_by(9);
        assert_eq!(fake.hunter.target, Some(8), "싸우던 상대를 바꾸지 않는다");
    }

    #[tokio::test(start_paused = true)]
    async fn roams_the_zone_of_its_prey_when_nothing_is_in_sight() {
        let mut fake = Fake::new(SWORDSMAN, 1, (128, 128));
        let mut outside = 0;
        for _ in 0..500 {
            fake.walk();
            outside += u32::from(zone_at(fake.at) == 1);
        }
        assert!(outside > 250, "{outside}");
    }
}
