//! 공격력 은혜가 늘리는 체력 짐과, 싸우다 환생하는 것.

use protocol::{ItemStack, boon, slot};

use super::*;
use crate::Boons;
use crate::player::CharacterSave;
use crate::world::testing::veteran;

const ORB: u8 = 8;
const BASE: u32 = 10_000;
const MOST: u32 = 2_147_483_647;

/// 손에 나무 카타나, 예비에 버들 지팡이를 들고 보스 곁에 선 사람. `powers`는 두 무기의 공격력 은혜.
fn blessed(sim: &mut Sim, name: &str, level: u8, powers: [u16; 2]) -> u16 {
    let mut boons = Boons::default();
    boons.powers[usize::from(KATANA) - 1] = powers[0];
    boons.powers[usize::from(STAFF) - 1] = powers[1];
    let gear = [(7, slot::MAIN), (31, slot::SPARE)];
    let items = gear.iter().zip(1..).map(|(&(item, slot), uid)| ItemStack {
        uid,
        item,
        plus: 0,
        slot,
    });
    sim.join(CharacterSave {
        level,
        pos: Some(Pos::new(EDGE.0, EDGE.1)),
        items: items.collect(),
        next_uid: 3,
        boons,
        ..CharacterSave::new_guest(name.into(), KATANA)
    })
}

/// 참여 중인 사람들과 싸우는 보스의 최대 체력. 바탕 체력에는 그 가운데 가장 큰 은혜를 곱한다.
fn load(sim: &Sim) -> u32 {
    boss(sim).max_hp
}

/// 마을로 데려가 환생시킨다.
fn reborn(sim: &mut Sim, id: u16) {
    put(sim, id, 128, 128);
    sim.rebirth(id, boon::POWER, KATANA);
    assert_eq!(sim.player(id).level, 1);
}

/// 0번과 여러 번 환생한 사람이 같은 보스 앞에 함께 서도 저마다 제 몸만큼 맞는다.
#[test]
fn it_strikes_each_person_as_hard_as_their_body_has_grown() {
    let mut sim = arena();
    let (atk, by) = (sim.world.boss_kind().atk, sim.world.boss.slot);
    let mut blow = |name: &str, times: u16, def: u16| {
        let id = blessed(&mut sim, name, 30, [times, 0]);
        let player = sim.player(id);
        (player.stats.def, player.stats.max_hp) = (def, 1_000_000);
        player.fill();
        let slot = slot_of(&sim, id);
        sim.world.hurt_player(by, slot, atk);
        1_000_000 - sim.player(id).hp
    };
    assert_eq!(atk, 80);
    assert_eq!([blow("가", 0, 10), blow("나", 0, 63)], [70, 20]);
    assert_eq!([blow("다", 3, 14), blow("라", 3, 81)], [90, 26]);
    assert_eq!(blow("마", 1000, 6363), 2020);
    assert_eq!(
        blow("바", u16::MAX, u16::MAX),
        458_825,
        "끝없이 환생해도 넘치지 않는다"
    );
}

#[test]
fn the_load_follows_level_and_the_boon_of_the_weapon_in_hand() {
    for (level, power, expected) in [
        (1, 0, BASE + 46),
        (30, 0, BASE + 41_400),
        (30, 3, 13_000 + 53_820),
        (30, 30, 40_000 + 165_600),
        (1, 1, 11_000 + 50),
        // 갓 환생한 사람은 제 몫이 거의 없다. 바탕도 함께 커져야 몇 초에 지우지 못한다.
        (1, 1000, 1_010_000 + 4_646),
    ] {
        let mut sim = arena();
        let id = blessed(&mut sim, "가", level, [power, 1000]);
        hit(&mut sim, id, 1);
        assert_eq!(load(&sim), expected, "{level}레벨, {power}번");
        assert_eq!(boss(&sim).hp, boss(&sim).max_hp - 1);
    }
}

#[test]
fn a_stronger_weapon_adds_health_before_its_blow_and_a_weaker_one_takes_none() {
    let mut sim = arena();
    let id = blessed(&mut sim, "가", 30, [3, 10]);
    hit(&mut sim, id, 1);
    let light = 13_000 + 53_820;
    boss_mut(&mut sim).hp = light / 2;
    sim.swap(id);
    assert_eq!(boss(&sim).max_hp, light, "들기만 해서는 늘지 않는다");
    hit(&mut sim, id, 1);
    let heavy = 20_000 + 82_800;
    assert_eq!((boss(&sim).hp, boss(&sim).max_hp), (heavy / 2 - 1, heavy));

    sim.advance_by(15);
    sim.swap(id);
    hit(&mut sim, id, 1);
    assert_eq!(boss(&sim).max_hp, heavy);
    // 한동안 쉬었다가 돌아오면 그때 든 무기로 새로 센다.
    put(&mut sim, id, 190, 236);
    sim.advance_by(310);
    assert_eq!(load(&sim), BASE);
    put(&mut sim, id, EDGE.0, EDGE.1);
    hit(&mut sim, id, 1);
    assert_eq!(load(&sim), light);
}

#[test]
fn rain_counts_as_fighting_with_the_orb_that_called_it() {
    let mut sim = arena();
    let gear = [(43, slot::MAIN), (7, slot::SPARE)];
    let items = gear.iter().zip(1..).map(|(&(item, slot), uid)| ItemStack {
        uid,
        item,
        plus: 0,
        slot,
    });
    let mut save = CharacterSave {
        items: items.collect(),
        next_uid: 3,
        ..veteran("가", ORB, 6, EDGE.0, EDGE.1)
    };
    save.boons.powers[usize::from(ORB) - 1] = 2;
    save.boons.powers[usize::from(KATANA) - 1] = 30;
    let id = sim.join(save);
    sim.advance();
    sim.skill(id, 80, 0);
    sim.advance();
    assert_eq!(load(&sim), (BASE + 41_400) * 120 / 100);
    let called = sim.world.tick;
    // 은혜가 훨씬 큰 카타나를 들었지만 때리는 것은 비뿐이다. 내려치기는 80틱에 처음 떨어진다.
    sim.swap(id);
    let mut health = boss(&sim).hp;
    for second in 1..=7 {
        sim.advance_by(10);
        assert_eq!(load(&sim), (BASE + 41_400) * 120 / 100);
        assert!(boss(&sim).hp < health, "{second}초");
        health = boss(&sim).hp;
        let last_at = sim.world.boss.fighters.last_at();
        assert_eq!(last_at, Some(called + second * 10));
    }
    assert_eq!(sim.world.boss.fighters.points("가"), Some(2));
    // 카타나로 때리면 그때 늘어난다.
    hit(&mut sim, id, 1);
    assert_eq!(load(&sim), (BASE + 41_400) * 4);
}

#[test]
fn an_ultimate_from_afar_counts_as_fighting_too() {
    let mut sim = arena();
    // 제단에서 28칸. 화면 끝은 32칸이다.
    let id = sim.join(veteran("가", KATANA, 6, 200, 236));
    sim.advance();
    sim.cast(id, 74, 0);
    assert_eq!(load(&sim), BASE + 41_400);
    assert!(boss(&sim).hp_pct() > 90);
    assert_eq!(sim.world.boss.fighters.points("가"), Some(1));
}

#[test]
fn a_rebirth_lifts_the_load_at_once_but_keeps_the_points() {
    let mut sim = arena();
    let id = blessed(&mut sim, "가", 30, [3, 0]);
    let other = blessed(&mut sim, "나", 30, [0, 0]);
    for id in [id, other] {
        hit(&mut sim, id, 1);
    }
    assert_eq!(load(&sim), 13_000 + 53_820 + 41_400);
    let max = boss(&sim).max_hp;
    boss_mut(&mut sim).hp = max / 2;
    reborn(&mut sim, id);
    assert_eq!(load(&sim), BASE + 41_400);
    assert_eq!(boss(&sim).hp, boss(&sim).max_hp / 2);
    assert_eq!(sim.world.boss.fighters.points("가"), Some(1));

    // 돌아와 때리면 1레벨로 다시 참여하고 점수는 이어진다.
    sim.advance_by(50);
    put(&mut sim, id, EDGE.0, EDGE.1);
    hit(&mut sim, id, 1);
    assert_eq!(load(&sim), 14_000 + 41_400 + 46 * 140 / 100);
    assert_eq!(sim.world.boss.fighters.points("가"), Some(2));
}

#[test]
fn the_prize_is_for_the_level_i_have_when_it_falls() {
    let mut sim = arena();
    let id = blessed(&mut sim, "가", 30, [0, 0]);
    let killer = sim.join_as("나", KATANA, 30, 227, 236);
    for window in 0..6 {
        let fighters = &mut sim.world.boss.fighters;
        fighters.fought("가".into(), (30, 100), 0, window, 6);
    }
    reborn(&mut sim, id);
    slay(&mut sim, killer);
    let reward = ServerMsg::Reward {
        exp: 95,
        gold: 100,
        help: false,
    };
    assert!(sim.tick(id).contains(&reward));
    assert_eq!(sim.player(id).level, 2);
}

#[test]
fn health_stops_growing_before_it_overflows() {
    let mut sim = arena();
    let ids: Vec<u16> = (0..12)
        .map(|i| blessed(&mut sim, &format!("p{i}"), 30, [u16::MAX, 0]))
        .collect();
    let share = (u64::from(BASE) + 41_400) * 655_450 / 100;
    hit(&mut sim, ids[0], 1);
    assert_eq!(u64::from(load(&sim)), share);
    let max = boss(&sim).max_hp;
    boss_mut(&mut sim).hp = max / 4 * 3;
    for &id in &ids[1..] {
        hit(&mut sim, id, 1);
        assert_eq!(boss(&sim).hp_pct(), 74);
    }
    assert_eq!(boss(&sim).max_hp, MOST);
    // 줄어들 때도 비율은 그대로다.
    for &id in &ids[..11] {
        reborn(&mut sim, id);
        assert_eq!(boss(&sim).hp_pct(), 74);
    }
    assert_eq!(u64::from(load(&sim)), share);
    assert_eq!(keep_ratio(MOST, MOST, MOST), MOST);
    assert_eq!(keep_ratio(MOST, MOST, BASE), BASE);
    assert_eq!(keep_ratio(BASE, BASE, MOST), MOST);
}

#[test]
fn a_rebirth_without_a_boss_changes_nothing_about_it() {
    // 한 번도 나온 적이 없을 때.
    let mut sim = Sim::new();
    let id = blessed(&mut sim, "가", 30, [0, 0]);
    let health = |sim: &Sim| (boss(sim).hp, boss(sim).max_hp);
    reborn(&mut sim, id);
    sim.advance();
    assert_eq!(health(&sim), (0, 0));

    // 싸우던 보스가 쓰러진 뒤와, 떠난 뒤.
    for leaves in [false, true] {
        let mut sim = arena();
        let id = blessed(&mut sim, "가", 30, [5, 0]);
        hit(&mut sim, id, 1);
        if leaves {
            put(&mut sim, id, 128, 128);
            sim.advance_by(LIFETIME);
        } else {
            slay(&mut sim, id);
        }
        assert!(sim.world.boss.since.is_none());
        let before = health(&sim);
        reborn(&mut sim, id);
        assert_eq!(health(&sim), before);
        sim.advance();
        summon(&mut sim);
        assert_eq!(health(&sim), (BASE, BASE));
    }

    // 나와 있어도 함께 싸우지 않았으면 그대로다.
    let mut sim = arena();
    let id = blessed(&mut sim, "가", 30, [0, 0]);
    reborn(&mut sim, id);
    assert_eq!(health(&sim), (BASE, BASE));
}
