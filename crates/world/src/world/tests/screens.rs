mod compare;

use std::collections::HashMap;

use protocol::{ItemStack, hit_kind, look, status};

use self::compare::{
    check_effects, check_monster_view_rule, check_self, check_view_rule, screen, truth,
    without_place,
};
use super::super::testing::{Client, is_ultimate, random_skill};
use super::fuzz::{random_boons, random_request};
use super::*;
use crate::focus::Focus;
use crate::look::Look;
use crate::map::{HEIGHT, LEFT, TOP, WIDTH};

/// 무작위로 아무 요청이나 보내고, 나갔다 돌아오는 동안 모든 화면이 서버와 같은지 본다.
#[test]
fn every_screen_matches_the_server() {
    // 마을 왼쪽 위 모서리에 걸쳐서, 마을 안팎을 오가며 싸우게 한다.
    let edge = |area| Field {
        center: Pos::new(90, 90),
        area,
        data: GameData::load(),
        has_boss: false,
    };
    let wide = (0..2).map(|seed| random_play(seed, 120, edge(100)));
    // 좁은 곳에 몰아 50명과 64마리 제한에 걸리게 한다.
    let crowded = (2..4).map(|seed| random_play(seed, 200, edge(24)));
    check_rare(wide.chain(crowded));
}

#[test]
fn every_screen_matches_the_server_around_the_boss() {
    let data = GameData::load();
    let field = Field {
        center: data.boss.altar(),
        area: 24,
        data,
        has_boss: true,
    };
    check_rare((4..7).map(|seed| random_play(seed, 100, field)));
}

/// 맵이 끝나는 곳에 보스와 몬스터까지 모아 놓아, 아무도 맵 밖을 딛거나 때리지 않는지 본다.
#[test]
fn every_screen_matches_the_server_at_the_ends_of_the_map() {
    let (right, bottom) = (LEFT + WIDTH as i16 - 1, TOP + HEIGHT as i16 - 1);
    let corners = [(LEFT, TOP), (right, TOP), (LEFT, bottom), (right, bottom)];
    let sides = [(128, TOP), (128, bottom), (LEFT, 128), (right, 128)];
    let field = |(x, y)| Field {
        center: Pos::new(x, y),
        area: 60,
        data: GameData::moved_to(Pos::new(x, y)),
        has_boss: true,
    };
    let ends = (7..).zip(corners.into_iter().chain(sides).map(field));
    check_rare(ends.map(|(seed, field)| random_play(seed, 100, field)));
}

/// 드물어서 한 판에서는 못 볼 수도 있는 것들을 여러 판에 걸쳐 봤는지 확인한다.
fn check_rare(plays: impl Iterator<Item = Rare>) {
    let plays: Vec<Rare> = plays.collect();
    let sum = |count: fn(&Rare) -> usize| plays.iter().map(count).sum::<usize>();
    assert!(sum(|play| play.deaths) > 5, "쓰러지는 것을 봤다");
    assert!(
        sum(|play| play.landings) > 5,
        "안전지대에 나타나는 것을 봤다"
    );
    assert!(sum(|play| play.leaps) > 0, "돌진을 봤다");
    assert!(sum(|play| play.rains) > 50, "비가 내리는 것을 봤다");
}

/// 한 판에서 본 횟수.
#[derive(Default)]
struct Rare {
    deaths: usize,
    /// 부활했거나, 바로 이동했거나, 환생해 처음 마을로 온 것.
    landings: usize,
    leaps: usize,
    /// 독의 비가 내리기 시작하거나 그친 것.
    rains: usize,
}

/// 사람과 몬스터를 흩어 놓을 곳.
#[derive(Clone, Copy)]
struct Field {
    center: Pos,
    /// 한 변의 길이.
    area: i16,
    data: &'static GameData,
    has_boss: bool,
}

impl Field {
    fn spot(&self, rng: &mut Rng) -> Pos {
        let near =
            |at: i16, rng: &mut Rng| at - self.area / 2 + rng.below(self.area as usize) as i16;
        loop {
            let pos = Pos::new(near(self.center.x, rng), near(self.center.y, rng));
            if pos.is_on_map() {
                return pos;
            }
        }
    }
}

/// 이때부터 아무도 새 요청을 보내지 않는다.
const QUIET_FROM: usize = 300;

fn random_play(seed: u64, people: usize, field: Field) -> Rare {
    let mut rng = Rng::new(seed);
    let mut sim = Sim::with_data(field.data, &battlefield(&mut rng, field));
    for i in 0..60 {
        let near = |at: i16, step: usize| at - 38 + (i * step % 57) as i16;
        let pos = Pos::new(near(field.center.x, 7), near(field.center.y, 13));
        if pos != field.center && pos.is_on_map() {
            sim.wall(pos.x, pos.y);
        }
    }
    if field.has_boss {
        sim.world.boss.comes_after(20);
    }
    let boss = usize::from(sim.world.boss.slot);
    let mut datagram_clients: HashMap<u16, LossyClient> = HashMap::new();
    let mut seqs: HashMap<u16, u16> = HashMap::new();
    let mut ids: Vec<u16> = Vec::new();
    let mut away: Vec<CharacterSave> = Vec::new();
    let mut seen_msgs: HashMap<std::mem::Discriminant<ServerMsg>, usize> = HashMap::new();
    let mut rare = Rare::default();
    let mut ultimates = 0;

    for round in 0..QUIET_FROM + 50 {
        // 마지막에는 요청을 멈추고 싸움도 멈춘다. 줄에 남은 세 걸음(9틱)과 다시 알리는
        // 시간(5틱)이 지나면 잃어버린 데이터그램이 있어도 위치가 맞아야 한다.
        let quiet = round >= QUIET_FROM;
        if quiet {
            sim.hold_monsters();
            // 보스는 얼지 않으므로 걸음과 공격을 막는다. 내려치기는 이어진다.
            let boss = &mut sim.world.monsters.all[boss];
            (boss.move_at, boss.attack_at) = (u32::MAX, u32::MAX);
        } else {
            if ids.len() < people && rng.below(3) > 0 {
                let save = random_fighter(&mut rng, round, field);
                let id = sim.join(save);
                ids.push(id);
            }
            if !ids.is_empty() && rng.below(6) == 0 {
                let id = ids.swap_remove(rng.below(ids.len()));
                datagram_clients.remove(&id);
                away.push(sim.leave(id));
            }
            if !away.is_empty() && rng.below(8) == 0 {
                let save = away.swap_remove(rng.below(away.len()));
                ids.push(come_back(&mut sim, save));
            }
            // 보스가 쓰러지는 것도 보려고 때가 되면 한꺼번에 깎는다.
            while round == 250 && field.has_boss && sim.world.monsters.all[boss].can_be_hurt() {
                let slot = sim.world.slot(ids[0]).unwrap();
                let much = u32::MAX;
                sim.world.wound(slot, boss as u16, much, hit_kind::NORMAL);
            }
            for &id in &ids {
                let fighter = sim.player(id);
                if fighter.level == 30 && zone_at(fighter.pos).is_safe() && rng.below(5) == 0 {
                    sim.rebirth(id, 1 + rng.below(4) as u8, 1 + rng.below(9) as u8);
                }
                let target = match rng.below(8) {
                    0 => ids[rng.below(ids.len())],
                    1 => sim.world.monsters.all[boss].id,
                    _ => nearest_monster(&sim.clients[&id], &mut rng),
                };
                let weapon = sim.player(id).bag.weapon().id;
                match rng.below(24) {
                    0..8 => {
                        let seq = seqs.entry(id).or_default();
                        *seq += 1;
                        sim.step(id, *seq, rng.below(4) as u8);
                    }
                    8..12 => sim.attack(id, target),
                    12..16 => sim.skill(id, random_skill(&mut rng, weapon), target),
                    16 => sim.swap(id),
                    17 => sim.world.handle(id, random_request(&mut rng, target)),
                    18 => sim.swap_to(id, slot::EXTRA + rng.below(3) as u8),
                    19 => sim.look(id, some_look(round + usize::from(id))),
                    dress @ (20 | 21) => {
                        let (uid, to) = [(ARMOR_UID, slot::ARMOR), (CHARM_UID, slot::ACCESSORY)]
                            [usize::from(dress == 21)];
                        let worn = |stack: &ItemStack| stack.slot != slot::BAG;
                        let ask = match sim.player(id).bag.get(uid).is_some_and(worn) {
                            true => ClientMsg::Unequip { uid },
                            false => ClientMsg::Equip { uid, slot: to },
                        };
                        sim.world.handle(id, ask);
                    }
                    _ => {}
                }
            }
        }

        let mut frames = Vec::new();
        sim.world.tick(|id, output| {
            let lossy = datagram_clients.entry(id).or_default();
            lossy.receive(output, &mut rng);
            frames.extend(output.single_frame().map(|frame| (id, frame)));
        });
        for (id, frame) in frames {
            let msgs = sim.clients.get_mut(&id).unwrap().receive_frame(&frame);
            for msg in &msgs {
                *seen_msgs.entry(std::mem::discriminant(msg)).or_default() += 1;
                match *msg {
                    ServerMsg::Death { id: who } => rare.deaths += usize::from(who == id),
                    ServerMsg::SkillFx { skill, .. } => {
                        ultimates += usize::from(is_ultimate(skill))
                    }
                    ServerMsg::Status {
                        status: status::RAIN,
                        ..
                    } => rare.rains += 1,
                    ServerMsg::Teleport { id: who, x, y } if who == id => {
                        match zone_at(Pos::new(x, y)).is_safe() {
                            true => rare.landings += 1,
                            false => rare.leaps += 1,
                        }
                    }
                    _ => {}
                }
            }
        }

        for &id in &ids {
            check_self(&mut sim, id);
            check_effects(&sim, id);
            let truth = truth(&sim.world, id);
            let lossy = &datagram_clients[&id].client;
            // 뛰어든 사람이 보는 쪽은 다음 틱에 알려 준다.
            let mut seen = screen(&sim.clients[&id]);
            for (seen, real) in seen.iter_mut().zip(&truth) {
                let slot = sim.world.slot(real.id);
                if slot.is_some_and(|slot| sim.world.leapt.contains(&slot)) {
                    seen.dir = real.dir;
                }
            }
            assert_eq!(seen, truth, "seed {seed} round {round}");

            if round >= QUIET_FROM + 15 {
                assert_eq!(screen(lossy), truth, "seed {seed} round {round}");
            } else {
                // 자리는 늦게 알 수 있지만 누가 있고 얼마나 다쳤는지는 언제나 맞다.
                assert_eq!(without_place(screen(lossy)), without_place(truth));
            }
            check_view_rule(&sim.world, id);
            check_monster_view_rule(&sim.world, id);
        }
    }
    let times = |msg: ServerMsg| {
        let found = seen_msgs.get(&std::mem::discriminant(&msg));
        found.copied().unwrap_or(0)
    };
    let kills = times(ServerMsg::Reward {
        exp: 0,
        gold: 0,
        help: false,
    });
    assert!(kills > 50, "잡음 {kills}");
    let reborn = times(ServerMsg::Reborn {
        id: 0,
        rebirths: 0,
        step_ms: 0,
    });
    assert!(reborn > 5, "환생을 본 수 {reborn}");
    assert!(ultimates > 50, "필살기를 본 수 {ultimates}");
    if field.has_boss {
        let points = times(ServerMsg::BossPoints { points: 0, need: 0 });
        assert!(points > 5, "점수 알림 {points}");
    }
    rare
}

/// 두 칸에 아무 무기나 들고, 전념과 레벨이 제각각인 사람.
/// `nth`마다 다른 겉모습. 가끔은 없는 것이다. 난수를 쓰지 않아 다른 일의 차례를 바꾸지 않는다.
/// 누구나 입는 무명옷과 도토리 목걸이. 들어올 때 이 번호로 가지고 있다.
const ROBE: u8 = 55;
const NECKLACE: u8 = 61;
const ARMOR_UID: u32 = 5;
const CHARM_UID: u32 = 6;

fn some_look(nth: usize) -> u32 {
    let nth = nth as u32;
    let unknown = u32::from(nth.is_multiple_of(7)) << 31;
    look::RACE.put(nth % 3) | look::SEX.put(nth / 3 % 2) | unknown
}

fn random_fighter(rng: &mut Rng, round: usize, field: Field) -> CharacterSave {
    let boons = random_boons(rng);
    let extra = if boons.slots > 0 {
        slot::EXTRA
    } else {
        slot::BAG
    };
    let items = [slot::MAIN, slot::SPARE, extra, slot::BAG].into_iter();
    let items = items.zip(1..).map(|(slot, uid)| ItemStack {
        uid,
        item: random_weapon(rng),
        plus: rng.below(4) as u16,
        slot,
    });
    // 갑옷과 장신구는 끼고 오는 사람도, 가방에 넣고 오는 사람도 있다.
    let dress = [
        (ARMOR_UID, ROBE, slot::ARMOR, round % 2),
        (CHARM_UID, NECKLACE, slot::ACCESSORY, round / 2 % 2),
    ];
    let dress = dress.map(|(uid, item, slot, bagged)| ItemStack {
        uid,
        item,
        plus: 0,
        slot: if bagged == 0 { slot } else { slot::BAG },
    });
    let items = items.chain(dress).collect();
    let level = match rng.below(8) {
        0 => 30,
        _ => 1 + rng.below(30) as u8,
    };
    // 30레벨은 가끔 환생하러 마을 모서리에 들어온다.
    let pos = match level == 30 && rng.below(3) == 0 {
        true => Pos::new(104 + rng.below(4) as i16, 104 + rng.below(4) as i16),
        false => field.spot(rng),
    };
    CharacterSave {
        level,
        // 필살기가 몬스터를 금방 쓸어버려도 쓰러지는 사람이 있게 다친 채 들어온다.
        hp: 1 + rng.below(50) as u32,
        items,
        next_uid: CHARM_UID + 1,
        gold: 2000,
        mp_potion: 5,
        focus: Focus {
            counts: std::array::from_fn(|_| rng.below(7) as u8),
            band: 0,
        },
        boons,
        visited: rng.next() as u8,
        pos: Some(pos),
        look: Look::parse(some_look(round)).unwrap_or_default(),
        ..CharacterSave::new_guest(format!("p{round}"), 1)
    }
}

/// 나갔던 그대로 돌아온다. 저장되지 않아 달라지는 것이 없어야 한다.
fn come_back(sim: &mut Sim, save: CharacterSave) -> u16 {
    let id = sim.join(save.clone());
    let back = sim.world.save(id).unwrap();
    match save.hp {
        // 쓰러진 채 나갔으면 안전지대에서 다시 시작하고, 거기는 가 본 곳이 된다.
        0 => {
            assert!(zone_at(back.pos.unwrap()).is_safe());
            assert_eq!(back.visited & save.visited, save.visited);
            let expected = CharacterSave {
                hp: back.hp,
                mp: back.mp,
                pos: back.pos,
                visited: back.visited,
                ..save
            };
            assert_eq!(back, expected);
        }
        _ => assert_eq!(back, save),
    }
    id
}

/// 1단계 일반 무기의 장비 번호.
fn random_weapon(rng: &mut Rng) -> u8 {
    let kind = 1 + rng.below(usize::from(WEAPON_KINDS)) as u8;
    GameData::load().starter(kind).id
}

/// 마을 밖의 서로 다른 칸에 종류를 섞어 100마리.
fn battlefield(rng: &mut Rng, field: Field) -> Vec<(u8, i16, i16)> {
    let mut spots = std::collections::HashSet::new();
    while spots.len() < 100 {
        let pos = field.spot(rng);
        if !zone_at(pos).is_safe() {
            spots.insert((pos.x, pos.y));
        }
    }
    let mut spots: Vec<_> = spots.into_iter().collect();
    spots.sort_unstable();
    spots
        .into_iter()
        .map(|(x, y)| (1 + rng.below(9) as u8, x, y))
        .collect()
}

/// 화면에 보이는 가장 가까운 몬스터. 가끔은 아무 번호나 고른다.
fn nearest_monster(client: &Client, rng: &mut Rng) -> u16 {
    if rng.below(10) == 0 {
        return rng.below(500) as u16;
    }
    let me = client.pos.unwrap_or(Pos::new(0, 0));
    client
        .others
        .iter()
        .filter(|(_, seen)| seen.monster.is_some())
        .min_by_key(|(id, seen)| (seen.pos.distance(me), **id))
        .map_or(0, |(&id, _)| id)
}

/// 데이터그램의 20%를 잃어버리고, 나머지는 최대 3틱 늦게 뒤섞여 받는다.
#[derive(Default)]
struct LossyClient {
    client: Client,
    in_flight: Vec<Vec<u8>>,
}

impl LossyClient {
    fn receive(&mut self, output: Output<'_>, rng: &mut Rng) {
        if let Some(frame) = output.stream_frame() {
            self.client.receive_frame(&frame);
        }
        self.in_flight.extend(output.datagrams());
        let mut i = 0;
        while i < self.in_flight.len() {
            match rng.below(10) {
                0..2 => drop(self.in_flight.swap_remove(i)),
                2..7 => {
                    let datagram = self.in_flight.swap_remove(i);
                    self.client.receive_datagram(&datagram);
                }
                _ => i += 1,
            }
        }
    }
}
