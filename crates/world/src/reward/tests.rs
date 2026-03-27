use super::*;
use crate::data::GameData;
use crate::growth::exp_need;
use crate::player::CharacterSave;
use crate::world::testing::{KATANA, Sim};

const RABBIT: u8 = 1;
/// 솔방울 두꺼비는 초급, 덤불 멧돼지는 중급, 칠흑 범은 고급 구역의 몬스터다.
const TOAD: u8 = 3;
const BOAR: u8 = 4;
const TIGER: u8 = 9;

/// 가만히 맞기만 하는 먹물 토끼 옆에 선 1레벨.
fn duel() -> (Sim, u16) {
    let mut sim = Sim::with_monsters(&[(RABBIT, 91, 90)]);
    sim.hold_monsters();
    let id = sim.join_at("가", 90, 90);
    sim.advance();
    (sim, id)
}

fn kind(id: u8) -> &'static Kind {
    let mut kinds = GameData::load().monsters.iter();
    kinds.find(|kind| kind.id == id).unwrap()
}

/// 받은 (경험치, 골드, 도움).
fn reward_of(msgs: &[ServerMsg]) -> Option<(u32, u32, bool)> {
    let mut rewards = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Reward { exp, gold, help } => Some((exp, gold, help)),
        _ => None,
    });
    let first = rewards.next();
    assert!(rewards.next().is_none(), "한 마리에 한 번만");
    first
}

fn exp_from(msgs: &[ServerMsg]) -> Option<u32> {
    reward_of(msgs).map(|(exp, ..)| exp)
}

/// 체력 1000인 몬스터를 `damage`(차례로 1번부터의 사람이 깎은 체력)만큼 때리고
/// `helpers`가 도왔을 때 사람마다 (몫, 도운 몫인지).
fn parts(monster: u8, damage: &[u32], helpers: &[u16]) -> Vec<(f64, bool)> {
    let mut kind = kind(monster).clone();
    kind.hp = 1000;
    let damage: Vec<_> = (1..).zip(damage.iter().copied()).collect();
    let parts = split(&GameData::load().share, &kind, &damage, helpers);
    // 소수 오차를 지운다.
    let round = |share: f64| (share * 1e6).round() / 1e6;
    let parts = parts.iter().map(|part| (round(part.share), part.help));
    parts.collect()
}

fn shares(monster: u8, damage: &[u32], helpers: &[u16]) -> Vec<f64> {
    let parts = parts(monster, damage, helpers).into_iter();
    parts.map(|(share, _)| share).collect()
}

#[test]
fn shares_follow_the_table_in_the_rules() {
    for (what, monster, damage, helpers, expected) in [
        ("혼자", BOAR, &[1000][..], &[][..], &[1.0][..]),
        ("둘이 반씩", BOAR, &[500, 500], &[], &[1.0, 1.0]),
        ("서로 고양까지", BOAR, &[500, 500], &[1, 2], &[1.0, 1.0]),
        ("오브가 도움", BOAR, &[850, 150], &[2], &[1.0, 0.5]),
        ("때리지 않고 도움", BOAR, &[1000], &[2], &[1.0, 0.5]),
        ("염주가 치유함", BOAR, &[600, 400], &[2], &[1.0, 0.8]),
        ("셋", BOAR, &[500, 450, 50], &[3], &[1.0, 0.9, 0.5]),
        (
            "넷이 똑같이",
            BOAR,
            &[250, 250, 250, 250],
            &[],
            &[0.5, 0.5, 0.5, 0.5],
        ),
        (
            "넷이 때리고 하나가 도움",
            BOAR,
            &[250, 250, 250, 250],
            &[5],
            &[0.5, 0.5, 0.5, 0.5, 0.4],
        ),
        ("초급 몬스터는 한 대만", TOAD, &[980, 20], &[], &[1.0, 0.5]),
        (
            "중급 몬스터는 때린 만큼",
            BOAR,
            &[980, 20],
            &[],
            &[1.0, 0.04],
        ),
    ] {
        assert_eq!(shares(monster, damage, helpers), expected, "{what}");
    }
}

#[test]
fn it_is_called_help_only_when_helping_paid_more_than_fighting() {
    let (own, helped) = (false, true);
    for (what, monster, damage, helpers, expected) in [
        ("도발하며 혼자", BOAR, &[1000][..], &[1][..], &[own][..]),
        ("버프만 건 오브", BOAR, &[1000], &[2], &[own, helped]),
        ("조금 때린 오브", BOAR, &[850, 150], &[2], &[own, helped]),
        ("많이 때린 염주", BOAR, &[600, 400], &[2], &[own, own]),
        ("두 몫이 같음", BOAR, &[750, 250], &[2], &[own, own]),
        ("초급에서 때리기만", TOAD, &[980, 20], &[], &[own, own]),
        ("초급에서 도움", TOAD, &[980, 20], &[2], &[own, helped]),
        ("모두 나가고 혼자 남음", BOAR, &[], &[1], &[helped]),
    ] {
        let parts = parts(monster, damage, helpers).into_iter();
        let help: Vec<bool> = parts.map(|(_, help)| help).collect();
        assert_eq!(help, expected, "{what}");
    }
}

#[test]
fn everyone_is_counted_once_and_bystanders_not_at_all() {
    // 2번은 무리의 다른 몬스터를 때려 쫓기기만 했다.
    assert_eq!(shares(BOAR, &[1000, 0], &[]), [1.0]);
    assert_eq!(shares(TOAD, &[1000, 0], &[]), [1.0]);
    // 여러 번 도와도, 때리면서 도와도 한 사람이다.
    assert_eq!(shares(BOAR, &[900, 100], &[2, 2]), [1.0, 0.5]);
    // 깎던 사람이 모두 나가고 도운 사람만 남았다.
    assert_eq!(shares(BOAR, &[], &[1]), [0.5]);
    assert!(shares(BOAR, &[], &[]).is_empty());
}

#[test]
fn halves_are_rounded_up() {
    assert_eq!(
        [0.25, 0.24, 0.0, 1.0].map(|s| portion(10, s)),
        [3, 2, 0, 10]
    );
    assert_eq!(portion(11, 0.5), 6);
    // 2 × 0.0625는 0.125라 36의 4.5다.
    assert_eq!(portion(36, 2.0 * f64::from(1_u32) / f64::from(16_u32)), 5);
}

#[test]
fn a_kill_is_shared_by_damage_really_dealt() {
    let (mut sim, id) = duel();
    let kind = kind(RABBIT);
    let friend = sim.join_at("나", 92, 90);
    let gone = sim.join_at("다", 92, 91);
    let dead = sim.join_at("라", 92, 89);
    // 무리의 다른 몬스터를 때려서 쫓기기만 한 사람.
    let chased = sim.join_at("마", 92, 88);
    sim.advance();
    sim.world.monsters.all[0].blame(chased, 0);
    let quarter = kind.hp / 4;
    for other in [friend, gone, dead] {
        sim.world.monsters.all[0].blame(other, quarter);
    }
    sim.player(dead).revive_at = Some(1000);
    sim.player(dead).hp = 0;
    sim.leave(gone);

    // 남은 체력을 넘는 피해는 몫에 들어가지 않는다.
    sim.world.monsters.all[0].hp = kind.hp - 3 * quarter;
    let target = sim.monster(0).id;
    sim.player(id).stats.atk = 500;
    sim.attack(id, target);
    sim.advance();

    // 남은 셋이 25%에 조금 못 미치지만, 초급 몬스터는 넷까지 적어도 50%다.
    let half = portion(exp_of(kind.level), 0.5);
    assert_eq!(exp_from(sim.last(id)), Some(half));
    assert_eq!(exp_from(sim.last(friend)), Some(half));
    assert_eq!(
        exp_from(sim.last(dead)),
        Some(half),
        "쓰러져 있어도 몫은 받는다"
    );
    assert_eq!(reward_of(sim.last(chased)), None);
}

#[test]
fn a_new_player_with_the_same_number_does_not_inherit_damage() {
    let (mut sim, id) = duel();
    let gone = sim.join_at("나", 92, 90);
    sim.world.monsters.all[0].blame(gone, 30);
    let save = sim.leave(gone);
    assert!(sim.monster(0).damage.is_empty());
    let again = sim.join(save);
    let monster = &mut sim.world.monsters.all[0];
    monster.hp = 1;
    let target = monster.id;
    sim.attack(id, target);
    sim.advance();
    assert_eq!(reward_of(sim.last(again)), None);
}

#[test]
fn helpers_are_paid_and_told_that_they_helped() {
    let mut sim = Sim::new();
    let [hitter, helper, gone] =
        ["가", "나", "다"].map(|name| sim.join_as(name, KATANA, 12, 90, 90));
    sim.leave(gone);
    let kind = kind(BOAR);
    sim.advance();
    // 나간 사람은 사람 수에도 들어가지 않는다.
    let damage = vec![(hitter, kind.hp / 2), (gone, kind.hp / 2)];
    sim.world.pay_out(kind, damage.clone(), &[helper, gone]);
    sim.advance();
    let (exp, _, help) = reward_of(sim.last(hitter)).unwrap();
    assert_eq!((exp, help), (41, false));
    let (exp, _, help) = reward_of(sim.last(helper)).unwrap();
    assert_eq!((exp, help), (portion(41, 0.5), true));
    // 혼자 남으면 함께 잡은 것이 아니다.
    sim.world.pay_out(kind, damage, &[]);
    let dealt = f64::from(kind.hp / 2) / f64::from(kind.hp);
    assert_eq!(exp_from(&sim.tick(hitter)), Some(portion(41, dealt)));
}

#[test]
fn a_monster_far_above_me_pays_like_one_five_levels_above() {
    let pay = |monster: u8, level: u8| {
        let mut sim = Sim::new();
        let id = sim.join_as("가", KATANA, level, 90, 90);
        sim.advance();
        let kind = kind(monster);
        let (mut exps, mut golds) = (Vec::new(), Vec::new());
        for _ in 0..400 {
            let save = sim.world.save(id).unwrap();
            sim.player(id).exp = 0;
            sim.world.pay_out(kind, vec![(id, kind.hp)], &[]);
            let (exp, gold, help) = reward_of(&sim.tick(id)).unwrap();
            assert!(!help);
            assert!(sim.player(id).gold >= save.gold + gold);
            exps.push(exp);
            golds.push(gold);
            sim.player(id).level = level;
        }
        exps.dedup();
        assert_eq!(exps.len(), 1, "경험치는 늘 같다");
        (
            exps[0],
            *golds.iter().min().unwrap(),
            *golds.iter().max().unwrap(),
        )
    };
    // 28레벨 범을 1레벨이 잡으면 6레벨만큼, 22레벨이면 27레벨만큼이다.
    assert_eq!(pay(TIGER, 1), (23, 6, 12));
    assert_eq!(pay(TIGER, 22), (86, 27, 54));
    assert_eq!(pay(TIGER, 23), (89, 28, 56));
    assert_eq!(pay(RABBIT, 20), (11, 2, 4), "낮은 몬스터는 제 레벨이다");
}

/// 바깥 땅은 더 주지만 환생한 만큼까지만이다.
#[test]
fn the_outer_lands_pay_more_up_to_what_i_have_grown() {
    // 땅마다 한 마리: 불개 84%, 삼족오 90%, 켈베로스 420%, 르뤼에의 권속 4,500%.
    let (hound, crow, cerberus, sleeper) = (11, 12, 40, 53);
    let pay = |monster: u8, level: u8, rebirths: u16| {
        let mut sim = Sim::new();
        let id = sim.join_as("가", KATANA, level, 90, 90);
        sim.player(id).boons.powers[0] = rebirths;
        sim.advance();
        let kind = kind(monster);
        let mut golds = Vec::new();
        for _ in 0..400 {
            sim.player(id).level = level;
            sim.player(id).exp = 0;
            sim.world.pay_out(kind, vec![(id, kind.hp)], &[]);
            let (exp, gold, _) = reward_of(&sim.tick(id)).unwrap();
            golds.push((exp, gold));
        }
        let exps = golds.iter().map(|&(exp, _)| exp);
        let (least, most) = (exps.clone().min().unwrap(), exps.max().unwrap());
        assert_eq!(least, most, "경험치는 늘 같다");
        let golds = golds.iter().map(|&(_, gold)| gold);
        (least, golds.clone().min().unwrap(), golds.max().unwrap())
    };
    // 25레벨이면 보상 레벨이 30이라 경험치 95, 골드 30~60이 온전한 몫이다.
    assert_eq!(pay(hound, 25, 5), (80, 25, 50));
    assert_eq!(pay(crow, 25, 0), (86, 27, 54));
    assert_eq!(
        pay(cerberus, 25, 0),
        (95, 30, 60),
        "처음 온 사람은 더 받지 않는다"
    );
    assert_eq!(pay(cerberus, 25, 7), (162, 51, 102));
    assert_eq!(pay(cerberus, 25, 32), (399, 126, 252));
    assert_eq!(pay(cerberus, 25, 1000), (399, 126, 252));
    // 보상이 가장 큰 것은 권하는 횟수(400번)에서도 아직 다 받지 못한다.
    assert_eq!(pay(sleeper, 25, 400), (3895, 1230, 2460));
    assert_eq!(pay(sleeper, 25, 440), (4275, 1350, 2700));
    assert_eq!(pay(sleeper, 25, 1000), (4275, 1350, 2700));
    assert_eq!(pay(TIGER, 25, 400), (89, 28, 56), "가운데 땅은 그대로다");
    // 1레벨은 6레벨 몬스터의 값에 곱한다.
    assert_eq!(pay(sleeper, 1, 440).0, 1035);
}

#[test]
fn a_scratch_earns_at_least_one_exp_but_maybe_no_gold() {
    let mut sim = Sim::new();
    let [a, b] = ["가", "나"].map(|name| sim.join_as(name, KATANA, 12, 90, 90));
    sim.advance();
    let kind = kind(BOAR);
    sim.world.pay_out(kind, vec![(a, kind.hp - 1), (b, 1)], &[]);
    sim.advance();
    assert_eq!(reward_of(sim.last(b)), Some((1, 0, false)));
}

#[test]
fn a_big_reward_can_raise_several_levels() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 90, 90);
    sim.tick(id);
    (sim.player(id).hp, sim.player(id).mp) = (1, 0);
    let slot = sim.world.slot(id).unwrap();
    sim.world.reward(slot, 20 + 80 + 7, 5, false);
    let msgs = sim.tick(id);
    assert_eq!(reward_of(&msgs), Some((107, 5, false)));
    assert!(msgs.contains(&ServerMsg::LevelUp { id, level: 3 }));
    let player = sim.player(id);
    assert_eq!((player.level, player.exp, player.gold), (3, 7, 5));
    assert_eq!(
        player.stats,
        crate::stats::Stats::of(3, &player.bag, &player.boons)
    );
    assert_eq!(player.hp, player.stats.max_hp, "체력과 마력을 모두 채운다");
    assert_eq!(player.mp, player.stats.max_mp);
    let ServerMsg::Stats { exp, exp_need, .. } = msgs[msgs.len() - 1] else {
        panic!("{msgs:?}");
    };
    assert_eq!((exp, exp_need), (7, 180));
}

#[test]
fn the_highest_level_earns_only_gold() {
    let mut sim = Sim::new();
    let id = sim.join_as("가", KATANA, MAX_LEVEL - 1, 90, 90);
    sim.tick(id);
    let slot = sim.world.slot(id).unwrap();
    sim.world
        .reward(slot, exp_need(MAX_LEVEL - 1) + 50, 0, false);
    sim.tick(id);
    assert_eq!((sim.player(id).level, sim.player(id).exp), (MAX_LEVEL, 0));
    sim.world.reward(slot, 50, 30, false);
    assert_eq!(reward_of(&sim.tick(id)), Some((0, 30, false)));
    assert_eq!((sim.player(id).exp, sim.player(id).gold), (0, 30));
    sim.world.reward(slot, 50, 0, false);
    assert!(sim.tick(id).is_empty());
}

#[test]
fn gold_stops_at_the_most_it_can_hold() {
    let mut sim = Sim::new();
    let id = sim.join_at("가", 90, 90);
    sim.player(id).gold = u32::MAX - 3;
    let slot = sim.world.slot(id).unwrap();
    sim.world.reward(slot, 0, 10, false);
    assert_eq!(sim.player(id).gold, u32::MAX);
}

#[test]
fn a_level_gained_while_dead_does_not_revive() {
    let mut sim = Sim::new();
    let id = sim.join(CharacterSave {
        pos: Some(crate::Pos::new(90, 90)),
        ..CharacterSave::new_guest("가".into(), KATANA)
    });
    sim.tick(id);
    sim.player(id).hp = 0;
    sim.player(id).revive_at = Some(20);
    let slot = sim.world.slot(id).unwrap();
    sim.world.reward(slot, 20, 0, false);
    sim.tick(id);
    assert_eq!((sim.player(id).level, sim.player(id).hp), (2, 0));
}
