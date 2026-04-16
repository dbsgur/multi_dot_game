//! 화면이 아는 것과 서버의 실제가 같은지 견준다.

use std::collections::BTreeMap;

use protocol::status;

use super::super::super::testing::{Client, Effects, Life, Seen, check_gear, dress};
use super::super::*;
use crate::monster::Mood;
use crate::status::Statuses;

/// 내 자리와 능력치, 가진 것, 재사용 대기는 언제나 서버와 같다.
pub(super) fn check_self(sim: &mut Sim, id: u16) {
    let now = sim.world.tick;
    let player = sim.player(id);
    let (pos, dead) = (player.pos, player.is_dead());
    let (stats, waits) = (player.stats_msg(), player.cooldowns.left(now));
    let boons = player.boons.msg();
    check_gear(player);
    assert!(player.hp <= player.stats.max_hp && player.mp <= player.stats.max_mp);
    assert_eq!(dead, player.hp == 0);
    let client = &sim.clients[&id];
    assert_eq!(client.pos, Some(pos));
    assert_eq!(client.dead, dead);
    assert_eq!(client.stats, Some(stats));
    assert_eq!(client.boons, Some(boons));
    let save = sim.world.save(id).unwrap();
    assert_eq!(client.items, save.items);
    assert_eq!(client.gear, Some(dress(&save.items)), "내가 낀 것");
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
pub(super) fn check_effects(sim: &Sim, id: u16) {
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
pub(super) struct Shown {
    pub id: u16,
    pos: Pos,
    pub dir: u8,
    hp_pct: u8,
    dead: bool,
    monster: Option<u8>,
    weapon: (u8, u16),
    life: Life,
}

/// 자리와 방향을 뺀, 한 사람이나 몬스터의 모습.
type Look = (u16, u8, bool, Option<u8>, (u8, u16), Life);

pub(super) fn without_place(shown: Vec<Shown>) -> Vec<Look> {
    shown
        .into_iter()
        .map(|s| (s.id, s.hp_pct, s.dead, s.monster, s.weapon, s.life))
        .collect()
}

pub(super) fn screen(client: &Client) -> Vec<Shown> {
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
            life: seen.life,
        }
    });
    let mut all: Vec<_> = shown.collect();
    all.sort_unstable_by_key(|s| s.id);
    all
}

/// 서버가 `id`에게 보여 주기로 한 플레이어와 몬스터의 실제 상태.
pub(super) fn truth(world: &World, id: u16) -> Vec<Shown> {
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
            weapon: (p.bag.hand().item, p.bag.hand().plus),
            life: Life {
                level: p.level,
                rebirths: p.boons.rebirths(),
                step_ms: p.boons.step_ms(),
                look: p.look.bits(),
                gear: p.bag.dress(),
            },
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
            weapon: (0, 0),
            life: Life::default(),
        }
    });
    let mut all: Vec<_> = players.chain(monsters).collect();
    all.sort_unstable_by_key(|s| s.id);
    all
}

/// 이번 틱에 다시 계산한 사람의 목록이 규칙과 맞는지, 구역 표를 쓰지 않고 확인한다.
pub(super) fn check_view_rule(world: &World, id: u16) {
    let slot = world.slot(id).unwrap();
    if !world.views_again(slot) {
        return;
    }
    let me = world.players[usize::from(slot)].as_ref().unwrap();
    let in_range = |other: &Player| {
        let apart = |a: i16, b: i16| a.div_euclid(16).abs_diff(b.div_euclid(16));
        apart(other.pos.x, me.pos.x) <= 2 && apart(other.pos.y, me.pos.y) <= 1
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
pub(super) fn check_monster_view_rule(world: &World, id: u16) {
    let slot = world.slot(id).unwrap();
    if !world.views_again(slot) {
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
