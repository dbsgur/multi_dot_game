use std::collections::{BTreeMap, HashMap};

use protocol::{ItemStack, hit_kind, status};

use super::super::testing::{Client, Effects, Seen};
use super::fuzz::{check_gear, random_request};
use super::*;
use crate::Zone;
use crate::focus::Focus;
use crate::monster::Mood;
use crate::status::Statuses;

/// 무작위로 아무 요청이나 보내고, 나갔다 돌아오는 동안 모든 화면이 서버와 같은지 본다.
#[test]
fn every_screen_matches_the_server() {
    // 마을 왼쪽 위 모서리에 걸쳐서, 마을 안팎을 오가며 싸우게 한다.
    let edge = |area| Field {
        center: Pos::new(90, 90),
        area,
        has_boss: false,
    };
    let wide = (0..2).map(|seed| random_play(seed, 120, edge(100)));
    // 좁은 곳에 몰아 50명과 64마리 제한에 걸리게 한다.
    let crowded = (2..4).map(|seed| random_play(seed, 200, edge(24)));
    assert!(wide.chain(crowded).sum::<usize>() > 0, "돌진을 봤다");
}

#[test]
fn every_screen_matches_the_server_around_the_boss() {
    let field = Field {
        center: GameData::load().boss.altar(),
        area: 24,
        has_boss: true,
    };
    let leaps = (4..7).map(|seed| random_play(seed, 100, field));
    assert!(leaps.sum::<usize>() > 0, "돌진을 봤다");
}

/// 사람과 몬스터를 흩어 놓을 곳.
#[derive(Clone, Copy)]
struct Field {
    center: Pos,
    /// 한 변의 길이.
    area: u8,
    has_boss: bool,
}

impl Field {
    fn spot(&self, rng: &mut Rng) -> Pos {
        let near = |at: u8, rng: &mut Rng| at - self.area / 2 + rng.below(self.area.into()) as u8;
        Pos::new(near(self.center.x, rng), near(self.center.y, rng))
    }
}

/// 이때부터 아무도 새 요청을 보내지 않는다.
const QUIET_FROM: usize = 300;

/// 돌진한 횟수를 돌려준다. 드물어서 한 판에서는 못 볼 수도 있다.
fn random_play(seed: u64, people: usize, field: Field) -> usize {
    let mut rng = Rng::new(seed);
    let mut sim = Sim::with_monsters(&battlefield(&mut rng, field));
    for i in 0..60 {
        let near = |at: u8, step: usize| at - 38 + (i * step % 57) as u8;
        let (x, y) = (near(field.center.x, 7), near(field.center.y, 13));
        if Pos::new(x, y) != field.center {
            sim.wall(x, y);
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
    let (mut deaths, mut revivals, mut leaps) = (0, 0, 0);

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
                    12..16 => sim.skill(id, (weapon - 1) * 8 + rng.below(8) as u8 + 1, target),
                    16 => sim.swap(id),
                    17 => sim.world.handle(id, random_request(&mut rng, target)),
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
                    ServerMsg::Death { id: who } => deaths += usize::from(who == id),
                    ServerMsg::Teleport { id: who, x, y } if who == id => {
                        match zone_at(Pos::new(x, y)) {
                            Zone::Town => revivals += 1,
                            _ => leaps += 1,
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
    assert!(
        kills > 50 && deaths > 5 && revivals > 5,
        "잡음 {kills}, 죽음 {deaths}, 부활 {revivals}"
    );
    if field.has_boss {
        let points = times(ServerMsg::BossPoints { points: 0, need: 0 });
        assert!(points > 5, "점수 알림 {points}");
    }
    leaps
}

/// 두 칸에 아무 무기나 들고, 전념과 레벨이 제각각인 사람.
fn random_fighter(rng: &mut Rng, round: usize, field: Field) -> CharacterSave {
    let items = [slot::MAIN, slot::SPARE, slot::BAG, slot::BAG].into_iter();
    let items = items.zip(1..).map(|(slot, uid)| ItemStack {
        uid,
        item: random_weapon(rng),
        plus: rng.below(4) as u8,
        slot,
    });
    let items = items.collect();
    CharacterSave {
        level: 1 + rng.below(30) as u8,
        items,
        next_uid: 5,
        gold: 2000,
        mp_potion: 5,
        focus: Focus {
            counts: std::array::from_fn(|_| rng.below(4) as u8),
            band: 0,
        },
        pos: Some(field.spot(rng)),
        ..CharacterSave::new_guest(format!("p{round}"), 1)
    }
}

/// 나갔던 그대로 돌아온다. 저장되지 않아 달라지는 것이 없어야 한다.
fn come_back(sim: &mut Sim, save: CharacterSave) -> u16 {
    let id = sim.join(save.clone());
    let back = sim.world.save(id).unwrap();
    match save.hp {
        // 쓰러진 채 나갔으면 마을에서 다시 시작한다.
        0 => {
            assert_eq!(zone_at(back.pos.unwrap()), Zone::Town);
            let (hp, mp, pos) = (back.hp, back.mp, back.pos);
            assert_eq!(
                back,
                CharacterSave {
                    hp,
                    mp,
                    pos,
                    ..save
                }
            );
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
fn battlefield(rng: &mut Rng, field: Field) -> Vec<(u8, u8, u8)> {
    let mut spots = std::collections::HashSet::new();
    while spots.len() < 100 {
        let pos = field.spot(rng);
        if zone_at(pos) != Zone::Town {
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

/// 내 자리와 능력치, 가진 것, 재사용 대기는 언제나 서버와 같다.
fn check_self(sim: &mut Sim, id: u16) {
    let now = sim.world.tick;
    let player = sim.player(id);
    let (pos, dead) = (player.pos, player.is_dead());
    let (stats, waits) = (player.stats_msg(), player.cooldowns.left(now));
    check_gear(player);
    assert!(player.hp <= player.stats.max_hp && player.mp <= player.stats.max_mp);
    assert_eq!(dead, player.hp == 0);
    let client = &sim.clients[&id];
    assert_eq!(client.pos, Some(pos));
    assert_eq!(client.dead, dead);
    assert_eq!(client.stats, Some(stats));
    let save = sim.world.save(id).unwrap();
    assert_eq!(client.items, save.items);
    assert_eq!(client.focus, (save.focus.counts.to_vec(), save.focus.band));
    assert_eq!(client.blocked, save.blocked);
    let waits: BTreeMap<u8, u32> = waits
        .iter()
        .map(|msg| match *msg {
            ServerMsg::Cooldown { skill, ms } => (skill, now + ms / 100),
            ref other => panic!("{other:?}"),
        })
        .collect();
    let mut shown = client.cooldowns.clone();
    shown.retain(|_, until| *until > now);
    assert_eq!(shown, waits);
}

/// 나와 보이는 모두에게 걸린 효과는, 막 보기 시작했어도 서버와 같다.
fn check_effects(sim: &Sim, id: u16) {
    let (world, client) = (&sim.world, &sim.clients[&id]);
    let real = |statuses: &Statuses| -> Effects {
        let msgs = statuses.msgs(0, world.tick);
        let all = msgs.map(|msg| match msg {
            ServerMsg::Status {
                status, value, ms, ..
            } => (status, (value, world.tick + u32::from(ms) / 100)),
            other => panic!("{other:?}"),
        });
        // `hold_monsters`가 알리지 않고 거는 것은 뺀다.
        all.filter(|&(kind, _)| kind != status::FREEZE).collect()
    };
    let shown = |effects: &Effects| -> Effects {
        let mut left = effects.clone();
        left.retain(|&kind, (_, until)| kind != status::FREEZE && *until > world.tick);
        left
    };
    let slot = world.slot(id).unwrap();
    assert_eq!(shown(&client.statuses), real(&world.player(slot).statuses));
    for &slot in world.views.visible(slot) {
        let player = world.player(slot);
        let seen = &client.others[&player.id].statuses;
        assert_eq!(shown(seen), real(&player.statuses));
    }
    for &slot in world.monsters.views.visible(slot) {
        let monster = &world.monsters.all[usize::from(slot)];
        let seen = &client.others[&monster.id].statuses;
        assert_eq!(shown(seen), real(&monster.statuses));
    }
}

/// 화면에 보이는 하나.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    id: u16,
    pos: Pos,
    dir: u8,
    hp_pct: u8,
    dead: bool,
    monster: Option<u8>,
    weapon: u8,
}

fn without_place(shown: Vec<Shown>) -> Vec<(u16, u8, bool, Option<u8>, u8)> {
    shown
        .into_iter()
        .map(|s| (s.id, s.hp_pct, s.dead, s.monster, s.weapon))
        .collect()
}

fn screen(client: &Client) -> Vec<Shown> {
    let shown = client.others.iter().map(|(&id, seen)| {
        let Seen { pos, dir, .. } = *seen;
        Shown {
            id,
            pos,
            dir,
            hp_pct: seen.hp_pct,
            dead: seen.dead,
            monster: seen.monster,
            weapon: seen.weapon,
        }
    });
    let mut all: Vec<_> = shown.collect();
    all.sort_unstable_by_key(|s| s.id);
    all
}

/// 서버가 `id`에게 보여 주기로 한 플레이어와 몬스터의 실제 상태.
fn truth(world: &World, id: u16) -> Vec<Shown> {
    let slot = world.slot(id).unwrap();
    let players = world.views.visible(slot).iter().map(|&slot| {
        let p = world.players[usize::from(slot)].as_ref().unwrap();
        Shown {
            id: p.id,
            pos: p.pos,
            dir: p.dir,
            hp_pct: p.hp_pct(),
            dead: p.is_dead(),
            monster: None,
            weapon: p.bag.hand().item,
        }
    });
    let monsters = world.monsters.views.visible(slot).iter().map(|&slot| {
        let m = &world.monsters.all[usize::from(slot)];
        let kind = &world.data.monsters[m.kind];
        assert!(!matches!(m.mood, Mood::Dead { .. }));
        Shown {
            id: m.id,
            pos: m.pos,
            dir: m.dir,
            hp_pct: m.hp_pct(),
            dead: false,
            monster: Some(kind.id),
            weapon: 0,
        }
    });
    let mut all: Vec<_> = players.chain(monsters).collect();
    all.sort_unstable_by_key(|s| s.id);
    all
}

/// 이번 틱에 다시 계산한 사람의 목록이 규칙과 맞는지, 구역 표를 쓰지 않고 확인한다.
fn check_view_rule(world: &World, id: u16) {
    let slot = world.slot(id).unwrap();
    if !(world.tick + u32::from(slot)).is_multiple_of(VIEW_PERIOD) {
        return;
    }
    let me = world.players[usize::from(slot)].as_ref().unwrap();
    let in_range = |other: &Player| {
        (other.pos.x / 16).abs_diff(me.pos.x / 16) <= 2
            && (other.pos.y / 16).abs_diff(me.pos.y / 16) <= 1
    };
    let visible = world.views.visible(slot);
    let (mut shown, mut hidden) = (Vec::new(), Vec::new());
    for (i, other) in world.players.iter().enumerate() {
        let Some(other) = other.as_ref().filter(|o| o.id != id) else {
            continue;
        };
        let distance = other.pos.distance(me.pos);
        if visible.contains(&(i as u16)) {
            assert!(in_range(other));
            shown.push(distance);
        } else if in_range(other) {
            hidden.push(distance);
        }
    }
    assert_eq!(shown.len(), VIEW_CAP.min(shown.len() + hidden.len()));
    if let (Some(farthest), Some(nearest)) = (shown.iter().max(), hidden.iter().min()) {
        assert!(farthest <= &(nearest + 2));
    }
}

/// 몬스터는 플레이어와 따로 64마리까지 보인다.
fn check_monster_view_rule(world: &World, id: u16) {
    let slot = world.slot(id).unwrap();
    if !(world.tick + u32::from(slot)).is_multiple_of(VIEW_PERIOD) {
        return;
    }
    let at = world.players[usize::from(slot)].as_ref().unwrap().pos;
    let near = world
        .monsters
        .all
        .iter()
        .filter(|m| !matches!(m.mood, Mood::Dead { .. }) && crate::grid::in_sight(at, m.pos))
        .count();
    let shown = world.monsters.views.visible(slot).len();
    assert_eq!(shown, near.min(64));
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
