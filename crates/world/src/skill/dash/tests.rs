use protocol::dir::{LEFT, RIGHT};
use protocol::{ServerMsg, reject};

use crate::map::Pos;
use crate::monster::Mood;
use crate::world::testing::{KATANA, Sim, hits, refusals};

const FOX: u8 = 7;
/// 그림자 걸음: 네 칸까지 뛰어든다.
const LEAP: u8 = 11;

/// (60, 60)에 선 카타나와, 가만히 있는 여우들. 첫째가 대상이다.
fn field(foxes: &[(i16, i16)]) -> (Sim, u16, u16) {
    let foxes: Vec<_> = foxes.iter().map(|&(x, y)| (FOX, x, y)).collect();
    let mut sim = Sim::with_monsters(&foxes);
    sim.hold_monsters();
    let id = sim.join_as("가", KATANA, 30, 60, 60);
    sim.advance_by(5);
    sim.world.monsters.all[0].hp = 50_000;
    let target = sim.monster(0).id;
    (sim, id, target)
}

fn leaps(msgs: &[ServerMsg]) -> Vec<(u16, i16, i16)> {
    let all = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Teleport { id, x, y } => Some((id, x, y)),
        _ => None,
    });
    all.collect()
}

/// 뛰어들어 선 칸. 거절당하면 이유.
fn leap(sim: &mut Sim, id: u16, target: u16) -> Result<Pos, u8> {
    sim.skill(id, LEAP, target);
    let msgs = sim.tick(id);
    let pos = sim.player(id).pos;
    match refusals(&msgs)[..] {
        [] => Ok(pos),
        [code] => Err(code),
        _ => panic!("{msgs:?}"),
    }
}

#[test]
fn it_lands_on_the_nearest_open_tile_beside_the_target() {
    let (mut sim, id, target) = field(&[(64, 60)]);
    let landed = leap(&mut sim, id, target).unwrap();
    assert_eq!(landed.x, 63, "가까운 쪽에 선다");
    assert_eq!(leaps(sim.last(id)), [(id, landed.x, landed.y)]);
    assert_eq!(hits(sim.last(id)).len(), 1, "뛰어든 뒤 때린다");

    // 가까운 쪽이 몬스터로 막혀 있으면 지나쳐서 옆이나 뒤에 선다.
    let ring = [(64, 60), (63, 59), (63, 60), (63, 61), (64, 59), (64, 61)];
    let (mut sim, id, target) = field(&ring);
    let landed = leap(&mut sim, id, target).unwrap();
    assert_eq!(landed.x, 65);
    assert_eq!(sim.player(id).dir, LEFT, "선 자리에서 대상을 본다");
}

#[test]
fn someone_already_beside_the_target_stays_put() {
    let (mut sim, id, target) = field(&[(61, 61)]);
    assert_eq!(leap(&mut sim, id, target), Ok(Pos::new(60, 60)));
    assert!(leaps(sim.last(id)).is_empty());
    assert_eq!(hits(sim.last(id)).len(), 1);
}

#[test]
fn without_a_way_nothing_is_spent() {
    // 물 건너편.
    let (mut sim, id, target) = field(&[(64, 60)]);
    for y in 40..80 {
        sim.wall(62, y);
    }
    let mp = sim.player(id).mp;
    assert_eq!(leap(&mut sim, id, target), Err(reject::OUT_OF_RANGE));
    assert_eq!(
        (sim.player(id).mp, sim.player(id).pos),
        (mp, Pos::new(60, 60))
    );
    assert!(hits(sim.last(id)).is_empty());
    // 한 칸이 뚫리면 곧바로 쓸 수 있다. 대기 시간도 시작되지 않았다.
    let (mut sim, id, target) = field(&[(64, 60)]);
    for y in (40..80).filter(|&y| y != 63) {
        sim.wall(62, y);
    }
    assert_eq!(leap(&mut sim, id, target).map(|pos| pos.x), Ok(63));

    // 설 자리가 모두 찼다.
    let around = (63..=65).flat_map(|x| (59..=61).map(move |y| (x, y)));
    let ring = around.filter(|&at| at != (64, 60));
    let foxes: Vec<_> = std::iter::once((64, 60)).chain(ring).collect();
    let (mut sim, id, target) = field(&foxes);
    assert_eq!(leap(&mut sim, id, target), Err(reject::OUT_OF_RANGE));
}

#[test]
fn a_far_way_around_is_not_a_leap() {
    // 울타리를 끼고 바로 맞은편이라도, 대상에게서 멀어지며 돌아가야 하면 뛰어들 수 없다.
    let (mut sim, id, target) = field(&[(62, 60)]);
    for y in 56..=64 {
        sim.wall(61, y);
    }
    assert_eq!(leap(&mut sim, id, target), Err(reject::OUT_OF_RANGE));
}

#[test]
fn nobody_lands_in_town() {
    let around = [(102, 119), (103, 119), (102, 120), (102, 121), (103, 121)];
    let foxes: Vec<_> = std::iter::once((103, 120)).chain(around).collect();
    let foxes: Vec<_> = foxes.iter().map(|&(x, y)| (FOX, x, y)).collect();
    let mut sim = Sim::with_monsters(&foxes);
    sim.hold_monsters();
    let id = sim.join_as("가", KATANA, 30, 100, 120);
    sim.advance_by(5);
    let target = sim.monster(0).id;
    assert_eq!(leap(&mut sim, id, target), Err(reject::OUT_OF_RANGE));
}

#[test]
fn waiting_steps_are_refused_and_everyone_sees_the_landing() {
    let (mut sim, id, target) = field(&[(60, 64)]);
    let watcher = sim.join_at("나", 66, 60);
    sim.advance_by(5);
    for seq in 1..=3 {
        sim.step(id, seq, RIGHT);
    }
    // 첫 걸음은 뛰기 전에 걷고, 나머지는 버려진다.
    let landed = leap(&mut sim, id, target).unwrap();
    let acks: Vec<_> = sim
        .last(id)
        .iter()
        .filter_map(|msg| match msg {
            ServerMsg::StepAck { seq, ok, .. } => Some((*seq, *ok)),
            _ => None,
        })
        .collect();
    assert_eq!(acks, [(1, true), (2, false), (3, false)]);
    assert_eq!(sim.clients[&id].pos, Some(landed));
    assert_eq!(leaps(sim.last(watcher)), [(id, landed.x, landed.y)]);
    assert!(sim.moves(watcher).is_empty(), "옮긴 틱에는 자리만 알린다");
    assert_eq!(sim.clients[&watcher].others[&id].pos, landed);

    sim.advance();
    let facing = (id, landed.x, landed.y, sim.player(id).dir);
    assert_eq!(Some(facing.3), landed.toward(Pos::new(60, 64)));
    assert_eq!(sim.moves(watcher), [facing], "보는 쪽은 다음 틱에 알린다");
    // 새 자리에서 이어 걷는다.
    sim.advance_by(3);
    sim.step(id, 4, RIGHT);
    sim.advance_by(3);
    let walked = Pos::new(landed.x + 1, landed.y);
    assert_eq!(sim.player(id).pos, walked);
    assert_eq!(sim.clients[&id].pos, Some(walked));
}

#[test]
fn dying_right_after_the_leap_leaves_the_body_where_it_landed() {
    let (mut sim, id, target) = field(&[(64, 60)]);
    let watcher = sim.join_at("나", 60, 63);
    sim.advance_by(5);
    let fox = &mut sim.world.monsters.all[0];
    fox.statuses.clear();
    fox.mood = Mood::Chase;
    (fox.attack_at, fox.move_at) = (0, u32::MAX);
    sim.player(id).hp = 1;
    let landed = leap(&mut sim, id, target).unwrap();
    assert!(sim.player(id).is_dead());
    for viewer in [id, watcher] {
        let msgs = sim.last(viewer);
        let at = |wanted: ServerMsg| msgs.iter().position(|msg| *msg == wanted).unwrap();
        let (x, y) = (landed.x, landed.y);
        assert!(at(ServerMsg::Teleport { id, x, y }) < at(ServerMsg::Death { id }));
    }
    let seen = &sim.clients[&watcher].others[&id];
    assert_eq!((seen.pos, seen.dead), (landed, true));
}

#[test]
fn with_no_target_it_slides_as_far_as_it_can() {
    /// 스킬을 쓴 것으로 알린 칸.
    fn spot(msgs: &[ServerMsg]) -> Option<(i16, i16)> {
        msgs.iter().find_map(|msg| match *msg {
            ServerMsg::SkillFx { x, y, .. } => Some((x, y)),
            _ => None,
        })
    }

    // 대상 옆에 서듯 사거리보다 한 칸 덜 가서, 바로 앞 칸을 벤다.
    let (mut sim, id, _) = field(&[(80, 80)]);
    sim.player(id).dir = RIGHT;
    assert_eq!(leap(&mut sim, id, 0), Ok(Pos::new(63, 60)));
    assert_eq!(leaps(sim.last(id)), [(id, 63, 60)]);
    assert_eq!(spot(sim.last(id)), Some((64, 60)));
    assert_eq!(sim.player(id).dir, RIGHT);
    assert!(hits(sim.last(id)).is_empty());

    // 막힌 곳 앞에서 멈추고, 벤 칸도 그만큼 가깝다.
    let (mut sim, id, _) = field(&[(80, 80)]);
    sim.player(id).dir = RIGHT;
    sim.wall(63, 60);
    assert_eq!(leap(&mut sim, id, 0), Ok(Pos::new(62, 60)));
    assert_eq!(spot(sim.last(id)), Some((63, 60)));

    // 한 칸도 못 가면 제자리에서 쓴다. 거절하지는 않는다.
    let (mut sim, id, _) = field(&[(80, 80)]);
    sim.player(id).dir = RIGHT;
    sim.wall(61, 60);
    let mp = sim.player(id).mp;
    assert_eq!(leap(&mut sim, id, 0), Ok(Pos::new(60, 60)));
    assert!(leaps(sim.last(id)).is_empty());
    assert_eq!(spot(sim.last(id)), Some((61, 60)));
    assert!(sim.player(id).mp < mp);

    // 선 칸의 바로 앞에 서 있는 것은 맞는다. 지나친 것과 그 너머의 것은 맞지 않는다.
    let (mut sim, id, target) = field(&[(64, 60), (62, 60), (65, 60)]);
    sim.player(id).dir = RIGHT;
    assert_eq!(leap(&mut sim, id, 0), Ok(Pos::new(63, 60)));
    let struck: Vec<u16> = hits(sim.last(id)).iter().map(|hit| hit.1).collect();
    assert_eq!(struck, [target]);
}
