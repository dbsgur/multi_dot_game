use protocol::dir::RIGHT;
use protocol::slot;

use super::*;
use crate::data::GameData;
use crate::focus::{Focus, FocusTrack};
use crate::player::{CharacterSave, WEAPON_KINDS};
use crate::world::testing::{KATANA, STAFF, Sim, hits, refusals, veteran};

mod every;
mod ultimate;

const FOX: u8 = 7;
const BEADS: u8 = 9;

const DRAW: u8 = 9;
const FLURRY: u8 = 10;
const FIREBALL: u8 = 41;
const NEBULA: u8 = 64;
const TOUCH: u8 = 65;

fn skill_of(id: u8) -> &'static Skill {
    GameData::load().skill(id).unwrap()
}

/// 필살기는 73번부터, 이동 스킬은 82번부터 무기마다 하나씩이다.
const SKILLS: std::ops::RangeInclusive<u8> = 1..=WEAPON_KINDS * 10;

/// 필살기까지 모든 스킬이 열린 사람. 전념이 여섯이라 스킬이 90% 세다.
fn master(name: &str, weapon: u8, x: i16, y: i16) -> CharacterSave {
    veteran(name, weapon, 6, x, y)
}

/// (90, 90)에 선 사람과, 맞기만 하는 몬스터들.
fn arena(weapon: u8, monsters: &[(i16, i16)]) -> (Sim, u16, Vec<u16>) {
    let foxes: Vec<_> = monsters.iter().map(|&(x, y)| (FOX, x, y)).collect();
    let mut sim = Sim::with_monsters(&foxes);
    sim.hold_monsters();
    let id = sim.join(master("가", weapon, 90, 90));
    sim.advance_by(5);
    let targets = sim.world.monsters.all.iter().map(|m| m.id).collect();
    (sim, id, targets)
}

fn victims(msgs: &[ServerMsg]) -> Vec<u16> {
    let mut victims: Vec<u16> = hits(msgs).iter().map(|hit| hit.1).collect();
    victims.sort_unstable();
    victims
}

/// 받아들여진 스킬의 번호.
fn accepted(msgs: &[ServerMsg]) -> Vec<u8> {
    let all = msgs.iter().filter_map(|msg| match msg {
        ServerMsg::Cooldown { skill, .. } => Some(*skill),
        _ => None,
    });
    all.collect()
}

#[test]
fn an_accepted_skill_is_paid_for_and_told() {
    let (mut sim, id, targets) = arena(KATANA, &[(91, 90), (91, 91)]);
    let skill = skill_of(DRAW);
    let mp = sim.player(id).mp;
    sim.skill(id, DRAW, targets[0]);
    let msgs = sim.tick(id);
    assert_eq!(
        msgs[..2],
        [
            ServerMsg::Cooldown {
                skill: DRAW,
                ms: skill.cooldown_ms
            },
            ServerMsg::SkillFx {
                src: id,
                skill: DRAW,
                x: 91,
                y: 90
            },
        ]
    );
    assert_eq!(sim.player(id).mp, mp - skill.mp);
    assert_eq!(sim.player(id).dir, RIGHT);

    let def = sim.world.data.monsters[usize::from(FOX) - 1].def;
    let damage = boosted(sim.player(id).stats.atk, skill.power * 1.9) - u32::from(def);
    assert_eq!(victims(&msgs), [targets[0]]);
    let hit = hits(&msgs)[0];
    assert_eq!((hit.2, hit.3), (damage, hit_kind::SKILL));
}

#[test]
fn every_skill_checks_unlock_mp_and_cooldown() {
    for id in SKILLS {
        let skill = skill_of(id);
        let (mut sim, me, targets) = arena(skill.weapon, &[(91, 90)]);

        let player = sim.player(me);
        let full = std::mem::replace(
            &mut player.focus,
            FocusTrack::restore(Focus::default(), 1, &Default::default()),
        );
        player.level = 1;
        sim.skill(me, id, targets[0]);
        let expected: &[u8] = match skill.unlock {
            crate::data::skill::Unlock::Base => &[],
            _ => &[reject::SKILL_LOCKED],
        };
        assert_eq!(refusals(&sim.tick(me)), expected, "스킬 {id}");

        let (mut sim, me, targets) = arena(skill.weapon, &[(91, 90)]);
        sim.player(me).focus = full;
        sim.player(me).mp = skill.mp - 1;
        sim.skill(me, id, targets[0]);
        assert_eq!(refusals(&sim.tick(me)), [reject::NOT_ENOUGH_MP]);

        let mut used_at = Vec::new();
        for tick in 0..=ticks(skill.cooldown_ms) {
            sim.player(me).mp = skill.mp;
            sim.world.monsters.all[0].hp = 10_000;
            sim.skill(me, id, targets[0]);
            if accepted(&sim.tick(me)) == [id] {
                used_at.push(tick);
            }
        }
        assert_eq!(used_at, [0, ticks(skill.cooldown_ms)], "스킬 {id}");
    }
}

#[test]
fn only_the_weapon_in_hand_counts() {
    let (mut sim, id, targets) = arena(KATANA, &[(91, 90)]);
    for other in SKILLS.filter(|&other| skill_of(other).weapon != KATANA) {
        sim.skill(id, other, targets[0]);
        assert_eq!(refusals(&sim.tick(id)), [reject::SKILL_LOCKED], "{other}");
    }
    for unknown in [0, 82, 254, 255] {
        sim.skill(id, unknown, targets[0]);
        assert_eq!(refusals(&sim.tick(id)), [reject::SKILL_LOCKED]);
    }
}

#[test]
fn reconnecting_keeps_and_tells_the_longest_cooldown() {
    let (mut sim, id, _) = arena(skill_of(NEBULA).weapon, &[]);
    sim.skill(id, NEBULA, 0);
    assert_eq!(accepted(&sim.tick(id)), [NEBULA]);
    let save = sim.leave(id);
    let left = 5;
    sim.advance_by(ticks(skill_of(NEBULA).cooldown_ms) - left - 1);
    let id = sim.join(save);
    sim.skill(id, NEBULA, 0);
    let msgs = sim.tick(id);
    assert_eq!(refusals(&msgs), [reject::COOLDOWN]);
    assert!(msgs.contains(&ServerMsg::Cooldown {
        skill: NEBULA,
        ms: left * 100
    }));
    sim.advance_by(left - 1);
    sim.skill(id, NEBULA, 0);
    assert_eq!(accepted(&sim.tick(id)), [NEBULA]);
    // 끝난 것은 알리지 않는다.
    sim.advance_by(ticks(skill_of(NEBULA).cooldown_ms));
    let save = sim.leave(id);
    let id = sim.join(save);
    assert!(accepted(&sim.tick(id)).is_empty());
}

#[test]
fn a_skill_rests_every_other_action_for_seven_ticks() {
    let rest = GameData::load().weapons.skill_rest_ticks;
    assert_eq!(rest, 7);
    // 기다릴 수 있는 두 틱 전부터 받아 주고, 나가는 것은 쉬는 시간이 끝난 틱이다.
    for asked in 1..=8 {
        let (mut sim, id, targets) = arena(KATANA, &[(91, 90)]);
        sim.world.monsters.all[0].hp = 10_000;
        sim.skill(id, DRAW, targets[0]);
        sim.advance_by(asked);
        sim.attack(id, targets[0]);
        sim.skill(id, FLURRY, targets[0]);
        let mut refused = 0;
        let mut done = Vec::new();
        for tick in asked..asked + 4 {
            let msgs = sim.tick(id);
            refused += refusals(&msgs).len();
            if !hits(&msgs).is_empty() {
                done.push((tick, accepted(&msgs).len(), hits(&msgs).len()));
            }
        }
        if asked < rest - 2 {
            assert_eq!((refused, &done[..]), (2, &[][..]), "{asked}틱 뒤");
        } else {
            let blows = 1 + usize::from(skill_of(FLURRY).hits);
            let expected = [(asked.max(rest), 1, blows)];
            assert_eq!((refused, &done[..]), (0, &expected[..]), "{asked}틱 뒤");
        }
    }
}

#[test]
fn pressing_every_key_at_once_uses_one_skill() {
    let (mut sim, id, targets) = arena(KATANA, &[(91, 90)]);
    for skill in DRAW..DRAW + 8 {
        sim.skill(id, skill, targets[0]);
    }
    let msgs = sim.tick(id);
    assert_eq!(accepted(&msgs), [DRAW]);
    assert_eq!(refusals(&msgs), [reject::COOLDOWN; 7]);
}

#[test]
fn a_circle_hits_everything_around_its_centre() {
    // 검무: 내 주변 한 칸. 화염구: 대상 주변 한 칸.
    let around = [(89, 89), (90, 91), (91, 90), (92, 90)];
    let (mut sim, id, targets) = arena(3, &around);
    sim.skill(id, 18, 0);
    assert_eq!(victims(&sim.tick(id)), targets[..3]);

    let spots = [(95, 90), (96, 91), (94, 89), (97, 90)];
    let (mut sim, id, targets) = arena(STAFF, &spots);
    sim.skill(id, FIREBALL, targets[0]);
    assert_eq!(victims(&sim.tick(id)), targets[..3]);
    sim.advance_by(ticks(skill_of(FIREBALL).cooldown_ms));
    sim.skill(id, FIREBALL, targets[3]);
    assert_eq!(refusals(&sim.tick(id)), [reject::OUT_OF_RANGE]);
}

#[test]
fn only_harmless_skills_work_in_town() {
    let mut sim = Sim::with_monsters(&[(FOX, 103, 120)]);
    sim.hold_monsters();
    for id in SKILLS {
        let skill = skill_of(id);
        let me = sim.join(master(&format!("p{id}"), skill.weapon, 104, 120));
        sim.advance();
        let target = sim.monster(0).id;
        sim.skill(me, id, target);
        let msgs = sim.tick(me);
        if skill.power > 0.0 || skill.target == Target::Enemy {
            assert_eq!(refusals(&msgs), [reject::NOT_IN_TOWN], "스킬 {id}");
        } else {
            assert_eq!(accepted(&msgs), [id]);
        }
        sim.leave(me);
    }
}

/// 염주를 든 사람이 `target`을 고르고 치유의 손길을 썼을 때 고른 사람의 자리. 체력은 되돌려 놓는다.
fn healed_at(sim: &mut Sim, id: u16, target: u16) -> Result<Pos, u8> {
    sim.advance_by(60);
    for player in sim.world.players.iter_mut().flatten() {
        player.mp = player.stats.max_mp;
        // 저절로 회복해서 순서가 바뀌지 않게 한다.
        player.regen.hp_from = u32::MAX;
    }
    let hps: Vec<u32> = sim.world.players.iter().flatten().map(|p| p.hp).collect();
    sim.skill(id, TOUCH, target);
    let msgs = sim.tick(id);
    for (player, hp) in sim.world.players.iter_mut().flatten().zip(hps) {
        player.hp = hp;
    }
    let at = msgs.iter().find_map(|msg| match *msg {
        ServerMsg::SkillFx { x, y, .. } => Some(Pos::new(x, y)),
        _ => None,
    });
    at.ok_or_else(|| refusals(&msgs)[0])
}

#[test]
fn healing_finds_the_most_hurt_unless_someone_is_chosen() {
    let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
    sim.hold_monsters();
    let id = sim.join(master("가", BEADS, 90, 90));
    let near = sim.join_at("나", 92, 90);
    let hurt = sim.join_at("다", 90, 95);
    let far = sim.join_at("라", 90, 96);
    let dead = sim.join_at("마", 91, 91);
    sim.advance_by(5);
    sim.player(far).hp = 1;
    (sim.player(dead).hp, sim.player(dead).revive_at) = (0, Some(u32::MAX));
    let fox = sim.monster(0).id;
    let me = Pos::new(90, 90);

    assert_eq!(healed_at(&mut sim, id, 0), Ok(me), "모두 같으면 나");
    // 남은 체력의 양이 아니라 비율로 고른다. 30레벨의 절반은 1레벨의 전부보다 많다.
    sim.player(hurt).hp /= 2;
    let half = sim.player(id).hp / 2;
    sim.player(id).hp = half + 10;
    assert_eq!(healed_at(&mut sim, id, 0), Ok(Pos::new(90, 95)));
    assert_eq!(
        healed_at(&mut sim, id, fox),
        Ok(Pos::new(90, 95)),
        "적을 고른 채로도"
    );
    sim.player(near).hp = sim.player(hurt).hp;
    assert_eq!(
        healed_at(&mut sim, id, 0),
        Ok(Pos::new(92, 90)),
        "같으면 가까운 사람"
    );

    for (chosen, at) in [(near, (92, 90)), (hurt, (90, 95)), (id, (90, 90))] {
        assert_eq!(healed_at(&mut sim, id, chosen), Ok(Pos::new(at.0, at.1)));
    }
    assert_eq!(healed_at(&mut sim, id, far), Err(reject::OUT_OF_RANGE));
    assert_eq!(healed_at(&mut sim, id, dead), Err(reject::NOT_FOUND));
    sim.advance_by(60);
    sim.player(far).moved_at = Some(sim.world.tick);
    sim.skill(id, TOUCH, far);
    assert_eq!(
        accepted(&sim.tick(id)),
        [TOUCH],
        "방금 움직였으면 1칸 봐준다"
    );
}

#[test]
fn cooldowns_belong_to_each_skill_even_across_weapons() {
    let mut sim = Sim::with_monsters(&[(FOX, 91, 90)]);
    sim.hold_monsters();
    let save = CharacterSave {
        items: sim_items(&[(7, slot::MAIN), (31, slot::SPARE)]),
        ..master("가", KATANA, 90, 90)
    };
    let id = sim.join(save);
    sim.advance();
    sim.world.monsters.all[0].hp = 10_000;
    let fox = sim.monster(0).id;
    let use_skill = |sim: &mut Sim, skill: u8| {
        sim.skill(id, skill, fox);
        let msgs = sim.tick(id);
        accepted(&msgs) == [skill]
    };
    assert!(use_skill(&mut sim, DRAW));
    sim.swap(id);
    assert!(
        !use_skill(&mut sim, FIREBALL),
        "쉬는 시간은 무기를 바꿔도 이어진다"
    );
    sim.advance_by(6);
    assert!(use_skill(&mut sim, FIREBALL));
    sim.advance_by(10);
    sim.swap(id);
    assert!(!use_skill(&mut sim, DRAW), "4초가 지나지 않았다");
    sim.advance_by(25);
    assert!(use_skill(&mut sim, DRAW));
}

fn sim_items(items: &[(u8, u8)]) -> Vec<protocol::ItemStack> {
    let stacks = items.iter().zip(1..).map(|(&(item, slot), uid)| {
        let plus = 0;
        protocol::ItemStack {
            uid,
            item,
            plus,
            slot,
        }
    });
    stacks.collect()
}

#[test]
fn the_chosen_target_is_hit_even_off_the_line() {
    // 찌르기: 앞으로 세 칸 직선. 대상은 (93, 92)로, 오른쪽을 보지만 두 줄 비켜 있다.
    let spots = [(93, 92), (92, 90), (93, 90), (94, 90), (89, 90), (92, 91)];
    let (mut sim, id, targets) = arena(1, &spots);
    sim.skill(id, 2, targets[0]);
    assert_eq!(victims(&sim.tick(id)), targets[..3]);
}

#[test]
fn whoever_falls_to_the_blow_gets_no_effect() {
    let (mut sim, id, targets) = arena(STAFF, &[(93, 90), (94, 90)]);
    sim.world.monsters.all[0].hp = 1;
    sim.skill(id, FIREBALL, targets[0]);
    let msgs = sim.tick(id);
    assert!(msgs.contains(&ServerMsg::Death { id: targets[0] }));
    let burning = msgs.iter().filter_map(|msg| match msg {
        ServerMsg::Status { id, .. } => Some(*id),
        _ => None,
    });
    assert_eq!(burning.collect::<Vec<_>>(), [targets[1]]);
}

#[test]
fn with_nothing_to_hit_a_skill_is_still_cast_ahead() {
    // 발도: 바로 앞 한 칸. 맞는 것이 없어도 값을 치르고 쓴다.
    let (mut sim, id, _) = arena(KATANA, &[(80, 80)]);
    let skill = skill_of(DRAW);
    let mp = sim.player(id).mp;
    sim.player(id).dir = RIGHT;
    sim.skill(id, DRAW, 0);
    let msgs = sim.tick(id);
    let (skill_id, ms) = (DRAW, skill.cooldown_ms);
    let fx = ServerMsg::SkillFx {
        src: id,
        skill: DRAW,
        x: 91,
        y: 90,
    };
    assert_eq!(
        msgs[..2],
        [
            ServerMsg::Cooldown {
                skill: skill_id,
                ms
            },
            fx
        ]
    );
    assert_eq!(sim.player(id).mp, mp - skill.mp);
    assert_eq!((sim.player(id).dir, hits(&msgs).len()), (RIGHT, 0));

    // 고르지 않았어도 그 칸에 서 있으면 맞는다. 옆 칸은 맞지 않는다.
    let (mut sim, id, targets) = arena(KATANA, &[(91, 90), (91, 91), (92, 90)]);
    sim.player(id).dir = RIGHT;
    sim.skill(id, DRAW, 0);
    assert_eq!(victims(&sim.tick(id)), targets[..1]);

    // 화염구: 다섯 칸 앞의 둘레 한 칸.
    let spots = [(95, 90), (96, 91), (94, 89), (97, 90), (91, 90)];
    let (mut sim, id, targets) = arena(STAFF, &spots);
    sim.player(id).dir = RIGHT;
    sim.skill(id, FIREBALL, 0);
    let msgs = sim.tick(id);
    assert_eq!(victims(&msgs), targets[..3]);
    assert!(msgs.contains(&ServerMsg::SkillFx {
        src: id,
        skill: FIREBALL,
        x: 95,
        y: 90
    }));

    // 찌르기: 앞으로 세 칸 직선. 보는 쪽은 그대로다.
    let (mut sim, id, targets) = arena(1, &[(92, 90), (93, 90), (94, 90), (92, 91), (89, 90)]);
    sim.player(id).dir = RIGHT;
    sim.skill(id, 2, 0);
    assert_eq!(victims(&sim.tick(id)), targets[..2]);
}

#[test]
fn a_chosen_target_out_of_reach_is_still_refused() {
    let (mut sim, id, targets) = arena(KATANA, &[(93, 90)]);
    let mp = sim.player(id).mp;
    sim.skill(id, DRAW, targets[0]);
    assert_eq!(refusals(&sim.tick(id)), [reject::OUT_OF_RANGE]);
    sim.skill(id, DRAW, 60_000);
    assert_eq!(refusals(&sim.tick(id)), [reject::NOT_FOUND]);
    assert_eq!(sim.player(id).mp, mp);
}

#[test]
fn nothing_is_cast_into_the_air_in_town() {
    let mut sim = Sim::new();
    let id = sim.join(master("가", KATANA, 120, 120));
    sim.advance_by(5);
    sim.skill(id, DRAW, 0);
    assert_eq!(refusals(&sim.tick(id)), [reject::NOT_IN_TOWN]);
}

fn deaths(msgs: &[ServerMsg]) -> usize {
    let all = msgs
        .iter()
        .filter(|msg| matches!(msg, ServerMsg::Death { .. }));
    all.count()
}

#[test]
fn every_blow_of_a_combo_is_told_even_after_the_target_falls() {
    // 연속 베기: 세 번. 첫 번에 쓰러져도 세 번 모두 보인다.
    let (mut sim, id, targets) = arena(KATANA, &[(91, 90)]);
    sim.world.monsters.all[0].hp = 1;
    sim.skill(id, FLURRY, targets[0]);
    let msgs = sim.tick(id);
    let blows = hits(&msgs);
    assert_eq!(blows.len(), 3);
    let amount = blows[0].2;
    assert!(amount > 1, "깎은 체력이 아니라 때린 세기다");
    for blow in &blows {
        assert_eq!(*blow, (id, targets[0], amount, hit_kind::SKILL, 0));
    }
    assert_eq!(deaths(&msgs), 1);
    let fell = msgs
        .iter()
        .position(|msg| matches!(msg, ServerMsg::Death { .. }));
    let last = msgs
        .iter()
        .rposition(|msg| matches!(msg, ServerMsg::Hit { .. }));
    assert!(last < fell, "쓰러졌다는 말이 맨 뒤다");
    assert!(sim.monster(0).is_dead());

    // 둘째 번에 쓰러지면 남은 한 번만 덧붙는다.
    let (mut sim, id, targets) = arena(KATANA, &[(91, 90)]);
    sim.world.monsters.all[0].hp = amount + 1;
    sim.skill(id, FLURRY, targets[0]);
    let left: Vec<u8> = hits(&sim.tick(id)).iter().map(|hit| hit.4).collect();
    assert_eq!((left.len(), left[1], left[2]), (3, 0, 0));
    assert!(left[0] > 0);

    // 칼바람: 둘레 두 칸을 두 번. 쓰러진 것과 버틴 것이 섞여도 저마다 두 번이다.
    let (mut sim, id, targets) = arena(3, &[(91, 90), (89, 90)]);
    sim.world.monsters.all[0].hp = 1;
    sim.world.monsters.all[1].hp = 50_000;
    sim.skill(id, 19, 0);
    let msgs = sim.tick(id);
    assert_eq!(
        victims(&msgs),
        [targets[0], targets[0], targets[1], targets[1]]
    );
    assert_eq!(deaths(&msgs), 1);
}
