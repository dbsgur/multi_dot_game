//! 데이터에 있는 스킬을 하나씩 실제로 써 보고, 둘레의 몬스터와 사람 모두를 살핀다.

use std::collections::BTreeMap;

use protocol::dir::{DOWN, UP};
use protocol::status;

use super::*;
use crate::status::Statuses;
use crate::vitals::Regen;

const HERE: Pos = Pos { x: 60, y: 60 };
/// 몬스터를 깔아 두는 거리. 화면 전체를 빼면 가장 먼 스킬의 범위보다 넓다.
const FIELD: i16 = 9;
const PLENTY: u32 = 50_000;

/// 사람이 서 있는 자리. `HERE`에서 (앞, 옆)이고, 마지막은 쓰러져 있다.
const FRIENDS: [(i16, i16); 9] = [
    (0, 0),
    (-1, 1),
    (2, -2),
    (3, 3),
    (4, 0),
    (0, -4),
    (-5, 5),
    (6, 1),
    (1, 0),
];

struct Stage {
    sim: Sim,
    skill: &'static Skill,
    dir: u8,
    id: u16,
    friends: Vec<u16>,
    /// 고른 대상의 번호와, 스킬의 가운데(앞, 옆).
    target: u16,
    center: (i16, i16),
}

/// `HERE`에서 `dir`을 보고 (앞, 옆)만큼 간 칸.
fn spot(dir: u8, (ahead, aside): (i16, i16)) -> Pos {
    let (dx, dy) = match dir {
        UP => (aside, -ahead),
        DOWN => (-aside, ahead),
        RIGHT => (ahead, aside),
        _ => (-ahead, -aside),
    };
    Pos::new(HERE.x + dx, HERE.y + dy)
}

fn far((a, b): (i16, i16), (x, y): (i16, i16)) -> i16 {
    (a - x).abs().max((b - y).abs())
}

impl Stage {
    fn set(id: u8) -> Self {
        let skill = skill_of(id);
        let dir = id % 4;
        let range = i16::from(skill.range);
        let center = match skill.target {
            Target::Enemy => (range, 0),
            Target::Me => (0, 0),
            Target::Ally => FRIENDS[2],
        };
        // 뛰어드는 스킬은 설 칸이 있어야 하므로 한 칸씩 건너 놓는다.
        let filled =
            |ahead: i16, aside: i16| skill.shape != Shape::Dash || (ahead + aside + range) % 2 == 0;
        let field = (-FIELD..=FIELD).flat_map(|ahead| (-FIELD..=FIELD).map(move |s| (ahead, s)));
        let spots: Vec<_> = field.filter(|&(a, s)| filled(a, s)).collect();
        let foxes: Vec<_> = spots.iter().map(|&at| spot(dir, at)).collect();
        let foxes: Vec<_> = foxes.iter().map(|at| (FOX, at.x, at.y)).collect();
        let mut sim = Sim::with_monsters(&foxes);
        for monster in &mut sim.world.monsters.all {
            (monster.hp, monster.max_hp) = (PLENTY, PLENTY);
            // 맞고도 가만히 있는다.
            monster.move_at = u32::MAX;
            monster.attack_at = u32::MAX;
        }
        let me = sim.join(master("나", skill.weapon, HERE.x, HERE.y));
        // 이동 스킬은 보던 쪽으로 간다. 나머지는 대상을 보거나 방향과 상관이 없다.
        sim.player(me).dir = dir;
        let friends: Vec<_> = FRIENDS
            .iter()
            .enumerate()
            .map(|(n, &at)| {
                let at = spot(dir, at);
                sim.join(master(&format!("벗{n}"), 1 + n as u8 % 9, at.x, at.y))
            })
            .collect();
        let fallen = sim.player(friends[FRIENDS.len() - 1]);
        (fallen.hp, fallen.revive_at) = (0, Some(u32::MAX));
        sim.advance_by(5);
        for &id in friends[..FRIENDS.len() - 1].iter().chain([&me]) {
            let player = sim.player(id);
            (player.hp, player.mp) = (10, 0);
        }
        let now = sim.world.tick;
        for &id in friends.iter().chain([&me]) {
            sim.player(id).regen = Regen::new(now, u32::MAX);
        }
        sim.player(me).fill();
        sim.player(me).hp = 10;
        let target = match skill.target {
            Target::Enemy => {
                let at = spots.iter().position(|&at| at == center).unwrap();
                sim.monster(at).id
            }
            Target::Me => 0,
            Target::Ally => friends[2],
        };
        Self {
            sim,
            skill,
            dir,
            id: me,
            friends,
            target,
            center,
        }
    }

    /// 모양이 (앞, 옆)의 몬스터에 닿는지.
    fn covers(&self, at: (i16, i16)) -> bool {
        let (ahead, aside) = at;
        match self.skill.shape {
            Shape::Single | Shape::Dash => self.skill.target == Target::Enemy && at == self.center,
            Shape::Arc(size) => ahead >= 0 && far(at, (0, 0)) <= size.into(),
            Shape::Line(size) => aside == 0 && (0..=size.into()).contains(&ahead),
            Shape::Circle(size) => far(at, self.center) <= size.into(),
            // 깔아 둔 몬스터는 모두 화면 안이다. 나오지 않은 보스만 멀리 있다.
            Shape::Screen => far(at, (0, 0)) <= FIELD,
            Shape::Step(_) | Shape::Backstep(_) => false,
        }
    }

    /// 배율을 곱하고 상한까지 낮춘 세기.
    fn strength(&mut self, effect: &crate::data::skill::Effect) -> f64 {
        use EffectKind::*;
        let hand = self.sim.player(self.id).bag.hand().item;
        let atk = self.sim.world.data.item(hand).unwrap().atk;
        let from_weapon = match self.skill.weapon {
            8 | 9 => 0.01 * f64::from(atk),
            _ => 0.0,
        };
        let value = effect.value * (1.9 + from_weapon);
        match effect.kind {
            AtkUp | Shield | Reduce | Reflect | Slow | Haste | Lifesteal | AtkDown | DefDown => {
                value.min(0.75)
            }
            _ => value.min(2.55),
        }
    }

    /// `to`가 가리키는 효과들의 (종류, 세기, ms).
    fn effects(&mut self, to: To) -> Vec<(EffectKind, f64, u32)> {
        let effects = self.skill.effects.iter().filter(|effect| effect.to == to);
        let scaled = effects.map(|effect| (effect.kind, self.strength(effect), effect.ms));
        scaled.collect()
    }
}

/// 걸려 있는 효과마다 (백분율, 남은 ms, 건 사람).
fn worn(statuses: &Statuses, now: u32) -> BTreeMap<u8, (u8, u32, u16)> {
    let all = statuses.msgs(0, now).map(|msg| match msg {
        ServerMsg::Status {
            status,
            value,
            ms,
            src,
            ..
        } => (status, (value, ms.into(), src)),
        other => panic!("{other:?}"),
    });
    all.collect()
}

fn expected_worn(effects: &[(EffectKind, f64, u32)], by: u16) -> BTreeMap<u8, (u8, u32, u16)> {
    let lasting = effects.iter().filter_map(|&(kind, value, ms)| {
        let percent = (value * 100.0).round() as u8;
        Some((kind.status()?, (percent, ms, by)))
    });
    lasting.collect()
}

#[test]
fn every_skill_reaches_exactly_whom_it_should() {
    for id in SKILLS {
        let mut stage = Stage::set(id);
        let (me, skill, dir) = (stage.id, stage.skill, stage.dir);
        let mp = stage.sim.player(me).mp;
        stage.sim.skill(me, id, stage.target);
        let msgs = stage.sim.tick(me);
        assert_eq!(accepted(&msgs), [id], "스킬 {id}: {msgs:?}");
        let now = stage.sim.world.tick;

        // 몬스터: 닿은 것만 다치고, 닿은 것만 효과가 걸린다.
        let blow = floor(f64::from(stage.sim.player(me).stats.atk) * skill.power * 1.9);
        let def = u32::from(stage.sim.world.data.monsters[usize::from(FOX) - 1].def);
        let each = match skill.power {
            0.0 => 0,
            _ => blow.saturating_sub(def).max(1) * u32::from(skill.hits),
        };
        let on_foes = match skill.target {
            Target::Ally => Vec::new(),
            _ => stage.effects(To::Target),
        };
        let mut dealt = 0;
        let mut helped_against = 0;
        let mut afflicted = 0;
        for slot in 0..stage.sim.world.monsters.all.len() {
            let monster = stage.sim.monster(slot);
            let (ahead, aside) = HERE.seen_from(dir, monster.pos);
            let reached = stage.covers((ahead, aside));
            let expected = if reached { each } else { 0 };
            let place = format!("스킬 {id}, 앞 {ahead} 옆 {aside}");
            assert_eq!(PLENTY - monster.hp, expected, "{place}");
            dealt += expected;
            let effects = if reached { &on_foes[..] } else { &[] };
            assert_eq!(
                worn(&monster.statuses, now),
                expected_worn(effects, me),
                "{place}"
            );
            // 독처럼 스스로 피해를 주는 효과는 도움이 아니라 싸움이다.
            let weakens = |&(kind, ..): &(EffectKind, f64, u32)| {
                use EffectKind::*;
                matches!(kind, Taunt | AtkDown | DefDown | Slow)
            };
            let helped = skill.power == 0.0 && effects.iter().any(weakens);
            let helpers = stage.sim.world.helpers_of(slot as u16, &[]);
            assert_eq!(helpers, vec![me; usize::from(helped)], "{place}");
            helped_against += u32::from(helped);
            afflicted += u32::from(!effects.is_empty());
        }

        // 사람: 나와, 범위 안에서 살아 있는 사람만 강해지거나 낫는다.
        let mut blessed = 0;
        let everyone =
            std::iter::once((me, (0, 0))).chain(stage.friends.clone().into_iter().zip(FRIENDS));
        for (who, at) in everyone.collect::<Vec<_>>() {
            let is_me = who == me;
            let alive = !stage.sim.player(who).is_dead();
            assert_eq!(alive, who != stage.friends[FRIENDS.len() - 1]);
            let mut effects = Vec::new();
            if is_me {
                effects.extend(stage.effects(To::Me));
            }
            let size = match skill.shape {
                Shape::Circle(size) => size.into(),
                _ => 0,
            };
            if alive && far(at, stage.center) <= size {
                effects.extend(stage.effects(To::Allies));
            }
            if skill.target == Target::Ally && who == stage.target {
                effects.extend(stage.effects(To::Target));
            }
            let player = stage.sim.player(who);
            let place = format!("스킬 {id}, 사람 {at:?}");
            let mut expected = expected_worn(&effects, me);
            if let Some(ms) = skill.lasts_ms.filter(|_| is_me) {
                expected.insert(status::RAIN, (0, ms, me));
            }
            assert_eq!(worn(&player.statuses, now), expected, "{place}");

            let gain = |kind: EffectKind, whole: f64| {
                let found = effects.iter().find(|effect| effect.0 == kind);
                found.map_or(0, |&(_, value, _)| (whole * value + 1e-6) as u32)
            };
            let (max_hp, max_mp) = (player.stats.max_hp, player.stats.max_mp);
            let healed =
                gain(EffectKind::Heal, max_hp.into()) + gain(EffectKind::Lifesteal, dealt.into());
            let hp = if alive { 10 + healed } else { 0 };
            assert_eq!(player.hp, hp.min(max_hp), "{place}");
            let left = if is_me { mp - skill.mp } else { 0 };
            let filled = gain(EffectKind::Mana, max_mp.into()) as u16;
            if alive {
                assert_eq!(player.mp, (left + filled).min(max_mp), "{place}");
            }

            blessed += u32::from(!effects.is_empty());
            let helped = !effects.is_empty() && !is_me && skill.power == 0.0;
            let bystander = stage.sim.world.monsters.all.len() as u16 - 1;
            let helpers = stage.sim.world.helpers_of(bystander, &[(who, 1)]);
            assert_eq!(helpers, vec![me; usize::from(helped)], "{place}");
        }

        // 자리는 뛰어드는 스킬과 이동 스킬만 바꾼다. 이동 스킬은 보던 쪽을 그대로 본다.
        let pos = stage.sim.player(me).pos;
        match skill.shape {
            Shape::Dash => {
                let target = spot(dir, stage.center);
                assert_eq!(pos.distance(target), 1, "스킬 {id}");
                assert!(stage.sim.world.monsters.is_open(&stage.sim.world.map, pos));
            }
            Shape::Step(size) | Shape::Backstep(size) => {
                let ahead = match skill.shape {
                    Shape::Step(_) => i16::from(size),
                    _ => -i16::from(size),
                };
                assert_eq!(pos, spot(dir, (ahead, 0)), "스킬 {id}");
                assert_eq!(stage.sim.player(me).dir, dir, "스킬 {id}");
            }
            _ => assert_eq!(pos, HERE),
        }
        // 아무 일도 하지 않는 스킬은 없다. 이동 스킬은 옮겨 가는 것이 하는 일이다.
        let did = dealt + helped_against + afflicted + blessed;
        assert_eq!(did == 0, skill.shape.moves(), "스킬 {id}");
        check_screen(&mut stage);
    }
}

/// 쓴 사람의 화면이 서버와 같은지.
fn check_screen(stage: &mut Stage) {
    let now = stage.sim.world.tick;
    let screen = |id: u16, sim: &Sim| {
        let client = &sim.clients[&stage.id];
        let shown = match client.others.get(&id) {
            Some(seen) => &seen.statuses,
            None if id == stage.id => &client.statuses,
            None => return None,
        };
        let left = shown
            .iter()
            .map(|(&kind, &(value, until))| (kind, (value, (until - now) * 100)));
        Some(left.collect::<BTreeMap<_, _>>())
    };
    let known = |statuses: &Statuses| {
        let worn = worn(statuses, now).into_iter();
        worn.map(|(kind, (value, ms, _))| (kind, (value, ms)))
            .collect::<BTreeMap<_, _>>()
    };
    let mut seen = 0;
    for monster in &stage.sim.world.monsters.all {
        if let Some(shown) = screen(monster.id, &stage.sim) {
            assert_eq!(shown, known(&monster.statuses), "스킬 {}", stage.skill.id);
            seen += 1;
        }
    }
    assert!(seen > 0);
    for id in stage.friends.iter().copied().chain([stage.id]) {
        let shown = screen(id, &stage.sim).expect("가까이 있는 사람은 보인다");
        assert_eq!(
            shown,
            known(&stage.sim.player(id).statuses),
            "스킬 {}",
            stage.skill.id
        );
    }
}
