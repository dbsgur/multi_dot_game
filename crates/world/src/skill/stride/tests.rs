use protocol::dir::{DOWN, LEFT, RIGHT, UP};
use protocol::{ServerMsg, reject};

use crate::data::GameData;
use crate::data::skill::{Shape, Target, Unlock};
use crate::data::ticks;
use crate::map::Pos;
use crate::player::WEAPON_KINDS;
use crate::world::testing::{KATANA, STAFF, Sim, hits, refusals};

const FOX: u8 = 7;
const BOW: u8 = 7;
/// 축지: 바라보는 쪽으로 다섯 칸.
const FLASH: u8 = 83;
/// 점멸: 여섯 칸.
const BLINK: u8 = 87;
/// 물러서기: 뒤로 네 칸.
const BACKSTEP: u8 = 88;
const HERE: Pos = Pos { x: 60, y: 60 };

/// 이동 스킬은 82번부터 무기마다 하나씩이다.
fn move_of(weapon: u8) -> u8 {
    WEAPON_KINDS * 9 + weapon
}

/// `HERE`에 서서 `dir`을 보는 1레벨.
fn stand(sim: &mut Sim, weapon: u8, dir: u8) -> u16 {
    let id = sim.join_as("가", weapon, 1, HERE.x, HERE.y);
    sim.advance_by(5);
    sim.player(id).dir = dir;
    id
}

fn leaps(msgs: &[ServerMsg]) -> Vec<(u16, i16, i16)> {
    let all = msgs.iter().filter_map(|msg| match *msg {
        ServerMsg::Teleport { id, x, y } => Some((id, x, y)),
        _ => None,
    });
    all.collect()
}

/// 이동 스킬을 쓰고 선 칸. 거절당하면 이유.
fn stride(sim: &mut Sim, id: u16, skill: u8) -> Result<Pos, u8> {
    sim.skill(id, skill, 0);
    let msgs = sim.tick(id);
    let pos = sim.player(id).pos;
    match refusals(&msgs)[..] {
        [] => Ok(pos),
        [code] => Err(code),
        _ => panic!("{msgs:?}"),
    }
}

#[test]
fn every_weapon_has_a_move_open_from_the_start() {
    let sizes = [4, 5, 3, 3, 4, 6, 4, 5, 5];
    for (weapon, size) in (1..=WEAPON_KINDS).zip(sizes) {
        let skill = GameData::load().skill(move_of(weapon)).unwrap();
        let shape = match weapon {
            BOW => Shape::Backstep(size),
            _ => Shape::Step(size),
        };
        assert_eq!((skill.weapon, skill.shape), (weapon, shape));
        assert_eq!((skill.unlock, skill.target), (Unlock::Base, Target::Me));
        assert_eq!((skill.power, skill.hits, skill.range), (0.0, 0, 0));
        assert!(skill.effects.is_empty() && skill.mp > 0 && skill.cooldown_ms >= 4000);

        // 갓 만든 1레벨도 쓴다.
        let mut sim = Sim::new();
        let id = stand(&mut sim, weapon, RIGHT);
        let far = i16::from(size);
        let to = match weapon {
            BOW => Pos::new(HERE.x - far, HERE.y),
            _ => Pos::new(HERE.x + far, HERE.y),
        };
        assert_eq!(stride(&mut sim, id, skill.id), Ok(to), "무기 {weapon}");
        assert_eq!(sim.player(id).dir, RIGHT, "보는 쪽은 그대로다");
    }
}

#[test]
fn it_goes_the_way_i_face_and_is_paid_for() {
    for (dir, to) in [
        (DOWN, (60, 65)),
        (UP, (60, 55)),
        (LEFT, (55, 60)),
        (RIGHT, (65, 60)),
    ] {
        let mut sim = Sim::new();
        let id = stand(&mut sim, KATANA, dir);
        let skill = GameData::load().skill(FLASH).unwrap();
        let mp = sim.player(id).mp;
        let to = Pos::new(to.0, to.1);
        assert_eq!(stride(&mut sim, id, FLASH), Ok(to));
        let msgs = sim.last(id);
        assert_eq!(
            msgs[..3],
            [
                ServerMsg::Cooldown {
                    skill: FLASH,
                    ms: skill.cooldown_ms
                },
                // 떠난 자리를 알린다.
                ServerMsg::SkillFx {
                    src: id,
                    skill: FLASH,
                    x: HERE.x,
                    y: HERE.y
                },
                ServerMsg::Teleport {
                    id,
                    x: to.x,
                    y: to.y
                },
            ]
        );
        assert!(hits(msgs).is_empty());
        assert_eq!(sim.player(id).mp, mp - skill.mp);
        assert_eq!(sim.player(id).dir, dir);
        assert_eq!(sim.clients[&id].pos, Some(to));

        // 다시 쓸 때까지 기다려야 한다.
        sim.advance_by(ticks(skill.cooldown_ms) / 2);
        assert_eq!(stride(&mut sim, id, FLASH), Err(reject::COOLDOWN));
        sim.advance_by(ticks(skill.cooldown_ms) / 2);
        assert!(stride(&mut sim, id, FLASH).is_ok());
    }
}

#[test]
fn it_stops_before_what_cannot_be_walked() {
    // 넷째 칸이 막혀 있으면 세 칸만 간다. 벽 너머가 비어 있어도 건너뛰지 않는다.
    let mut sim = Sim::new();
    sim.wall(64, 60);
    let id = stand(&mut sim, STAFF, RIGHT);
    assert_eq!(stride(&mut sim, id, BLINK), Ok(Pos::new(63, 60)));
    assert_eq!(leaps(sim.last(id)), [(id, 63, 60)]);

    // 물러서는 쪽이 막혀도 마찬가지다.
    let mut sim = Sim::new();
    sim.wall(57, 60);
    let id = stand(&mut sim, BOW, RIGHT);
    assert_eq!(stride(&mut sim, id, BACKSTEP), Ok(Pos::new(58, 60)));
    assert_eq!(sim.player(id).dir, RIGHT);
}

#[test]
fn blocked_at_once_nothing_is_spent() {
    for (weapon, skill, wall) in [(STAFF, BLINK, 61), (BOW, BACKSTEP, 59)] {
        let mut sim = Sim::new();
        sim.wall(wall, 60);
        let id = stand(&mut sim, weapon, RIGHT);
        let mp = sim.player(id).mp;
        assert_eq!(stride(&mut sim, id, skill), Err(reject::OUT_OF_RANGE));
        assert_eq!((sim.player(id).mp, sim.player(id).pos), (mp, HERE));
        assert!(leaps(sim.last(id)).is_empty());
        // 재사용도 쉬는 시간도 시작되지 않아, 돌아서면 곧바로 쓴다.
        sim.player(id).dir = UP;
        let up = match skill {
            BACKSTEP => Pos::new(60, 64),
            _ => Pos::new(60, 54),
        };
        assert_eq!(stride(&mut sim, id, skill), Ok(up));
    }
}

#[test]
fn monsters_and_people_do_not_stand_in_the_way() {
    let mut sim = Sim::with_monsters(&[(FOX, 61, 60), (FOX, 65, 60)]);
    sim.hold_monsters();
    let id = stand(&mut sim, KATANA, RIGHT);
    sim.join_at("나", 63, 60);
    sim.advance();
    // 걸을 때처럼 지나가고, 몬스터가 선 칸에도 선다.
    assert_eq!(stride(&mut sim, id, FLASH), Ok(Pos::new(65, 60)));
    assert!(hits(sim.last(id)).is_empty(), "지나가며 때리지 않는다");
}

#[test]
fn it_works_in_town_and_remembers_a_safe_zone_it_enters() {
    // 동쪽 마을은 x 304부터다. 다섯 칸을 가다 들어서면 가 본 곳이 된다.
    let mut sim = Sim::new();
    let id = sim.join_as("가", KATANA, 1, 300, 120);
    sim.advance_by(5);
    sim.player(id).dir = RIGHT;
    assert_eq!(stride(&mut sim, id, FLASH), Ok(Pos::new(305, 120)));
    let visited = ServerMsg::Visited { zones: 0b11 };
    assert!(sim.last(id).contains(&visited), "{:?}", sim.last(id));
    assert_eq!(sim.world.save(id).unwrap().visited, 0b11);

    // 마을 안에서도 쓴다.
    let skill = GameData::load().skill(FLASH).unwrap();
    sim.advance_by(ticks(skill.cooldown_ms));
    assert_eq!(stride(&mut sim, id, FLASH), Ok(Pos::new(310, 120)));
    assert!(!sim.last(id).contains(&visited), "한 번만 알린다");
}

#[test]
fn waiting_steps_are_refused_and_everyone_sees_where_i_went() {
    let mut sim = Sim::new();
    let id = stand(&mut sim, BOW, UP);
    let watcher = sim.join_at("나", 66, 60);
    sim.advance_by(5);
    for seq in 1..=3 {
        sim.step(id, seq, RIGHT);
    }
    // 첫 걸음은 쓰기 전에 걷고, 나머지는 버려진다. 그 걸음으로 오른쪽을 보게 되어 왼쪽으로 물러난다.
    let landed = stride(&mut sim, id, BACKSTEP).unwrap();
    assert_eq!(landed, Pos::new(57, 60));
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
    let facing = (id, landed.x, landed.y, RIGHT);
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
fn the_dead_do_not_move() {
    let mut sim = Sim::new();
    let id = stand(&mut sim, KATANA, RIGHT);
    let player = sim.player(id);
    (player.hp, player.revive_at) = (0, Some(u32::MAX));
    let mp = sim.player(id).mp;
    sim.skill(id, FLASH, 0);
    let msgs = sim.tick(id);
    assert!(leaps(&msgs).is_empty() && refusals(&msgs).is_empty());
    assert_eq!((sim.player(id).pos, sim.player(id).mp), (HERE, mp));
}

#[test]
fn moving_is_not_fighting() {
    // 5레벨부터 전념을 센다. 이동 스킬만 써서는 이번 구간의 무기가 정해지지 않는다.
    let mut sim = Sim::new();
    let id = sim.join_as("가", KATANA, 5, HERE.x, HERE.y);
    sim.advance_by(20);
    assert_eq!(sim.world.save(id).unwrap().focus.band, 0);
    sim.player(id).dir = RIGHT;
    assert!(stride(&mut sim, id, FLASH).is_ok());
    assert_eq!(sim.world.save(id).unwrap().focus.band, 0);
    // 남의 무기의 이동 스킬은 쓸 수 없다.
    sim.advance_by(20);
    assert_eq!(stride(&mut sim, id, BLINK), Err(reject::SKILL_LOCKED));
}
