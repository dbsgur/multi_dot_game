use protocol::{ServerMsg, hit_kind};

use crate::data::Kind;
use crate::events::{Audience, Who};
use crate::grid::{Grid, in_sight};
use crate::map::{MAP_SIZE, Map, Pos, Zone, index_of, zone_at};
use crate::movement::SETTLE_TICKS;
use crate::output::Trace;
use crate::player::percent;
use crate::spawn::Home;
use crate::view::{MONSTER_VIEW_CAP, Views};
use crate::world::{NO_SLOT, World};

/// 나온 자리에서 이보다 멀어지면 추격을 포기한다.
pub(crate) const LEASH: u8 = 12;
/// 할 일이 없을 때 돌아다니는 범위.
const WANDER: u8 = 3;
/// 다시 나올 때 자기 자리에서 떨어질 수 있는 거리.
const RESPAWN_SPREAD: u8 = 2;
/// 한가한 몬스터가 주변을 살피는 간격(틱).
const NOTICE_PERIOD: u32 = 5;
/// 새로 나오거나 추격을 포기한 뒤 먼저 공격하지 않는 틱 수.
/// 화면에 나타나기도 전에 때리거나, 갈 수 없는 곳의 사람을 두고 오락가락하지 않게 한다.
const REST_TICKS: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mood {
    Idle,
    Chase,
    /// 추격을 포기하고 돌아가는 중. 공격받지 않는다.
    Return,
    Dead {
        respawn_at: u32,
    },
}

pub(crate) struct Monster {
    /// 다시 나올 때마다 바뀐다.
    pub id: u16,
    /// `GameData::monsters`의 순서.
    pub kind: usize,
    pub pos: Pos,
    pub dir: u8,
    pub hp: u16,
    pub mood: Mood,
    /// 준 사람의 번호와 실제로 깎은 체력. 0은 아직 때리지 않았지만 노리기로 한 사람이다.
    pub damage: Vec<(u16, u16)>,
    pub moved_at: Option<u32>,
    pub frozen_until: u32,
    pub attack_at: u32,
    home: Home,
    settle_at: Option<u32>,
    move_at: u32,
    /// 이 틱까지는 먼저 공격하지 않는다.
    rest_until: u32,
}

impl Monster {
    pub fn can_be_hurt(&self) -> bool {
        matches!(self.mood, Mood::Idle | Mood::Chase)
    }

    pub fn hp_pct(&self, kind: &Kind) -> u8 {
        percent(self.hp, kind.hp)
    }

    pub fn enter_msg(&self, kind: &Kind) -> ServerMsg {
        ServerMsg::EnterMonster {
            id: self.id,
            kind: kind.id,
            x: self.pos.x,
            y: self.pos.y,
            dir: self.dir,
            hp_pct: self.hp_pct(kind),
        }
    }

    /// 쫓기 시작한다. 어슬렁거리던 간격은 버리고 한 걸음만큼만 멈칫한다.
    fn give_chase(&mut self, kind: &Kind, now: u32) {
        self.mood = Mood::Chase;
        self.move_at = self.move_at.min(now + kind.move_ticks);
    }

    pub fn blame(&mut self, player: u16, dealt: u16) {
        match self.damage.iter_mut().find(|(id, _)| *id == player) {
            Some((_, total)) => *total += dealt,
            None => self.damage.push((player, dealt)),
        }
    }
}

/// 몬스터들. 자리 번호는 나오는 자리마다 하나씩이고 죽어도 바뀌지 않는다.
pub(crate) struct Monsters {
    pub all: Vec<Monster>,
    pub grid: Grid,
    pub views: Views,
    /// 자리 번호별로 이번 틱의 이동.
    pub traces: Vec<Trace>,
    slot_of: Vec<u16>,
    /// 몬스터가 서 있는 칸.
    occupied: Vec<bool>,
    /// 이번 틱에 죽은 자리. 죽었다고 알릴 때까지는 보이는 목록에 남아 있어야 한다.
    fallen: Vec<u16>,
}

impl Monsters {
    /// 처음에는 모두 비어 있고 첫 틱에 나온다.
    pub fn new(viewers: usize, homes: Vec<Home>) -> Self {
        let count = homes.len();
        let all = homes
            .into_iter()
            .map(|home| Monster {
                id: 0,
                kind: home.kind,
                pos: home.pos,
                dir: protocol::dir::DOWN,
                hp: 0,
                mood: Mood::Dead { respawn_at: 0 },
                damage: Vec::new(),
                moved_at: None,
                frozen_until: 0,
                home,
                settle_at: None,
                move_at: 0,
                attack_at: 0,
                rest_until: 0,
            })
            .collect();
        Self {
            all,
            grid: Grid::new(count),
            views: Views::new(viewers, count, MONSTER_VIEW_CAP),
            traces: vec![Trace::Still; count],
            slot_of: vec![NO_SLOT; usize::from(u16::MAX) + 1],
            occupied: vec![false; MAP_SIZE * MAP_SIZE],
            fallen: Vec::new(),
        }
    }

    /// 살아 있는 몬스터의 자리 번호.
    pub fn find(&self, id: u16) -> Option<u16> {
        Some(self.slot_of[usize::from(id)]).filter(|&slot| slot != NO_SLOT)
    }

    /// `center`에서 `radius` 안에 있는, 때릴 수 있는 몬스터들.
    pub fn hittable(&self, center: Pos, radius: u8) -> Vec<u16> {
        self.grid
            .around(center)
            .filter(|entry| entry.pos.distance(center) <= radius)
            .map(|entry| entry.slot)
            .filter(|&slot| self.all[usize::from(slot)].can_be_hurt())
            .collect()
    }

    /// 몬스터가 새로 디딜 수 있는 칸인지.
    fn is_open(&self, map: &Map, pos: Pos) -> bool {
        can_stand(map, pos) && !self.occupied[index_of(pos)]
    }

    pub fn appear(&mut self, slot: u16, id: u16, pos: Pos, kind: &Kind, now: u32) {
        let monster = &mut self.all[usize::from(slot)];
        monster.id = id;
        monster.pos = pos;
        monster.hp = kind.hp;
        monster.mood = Mood::Idle;
        monster.moved_at = None;
        monster.frozen_until = 0;
        monster.settle_at = None;
        monster.move_at = now + REST_TICKS;
        monster.attack_at = now;
        monster.rest_until = now + REST_TICKS;
        self.slot_of[usize::from(id)] = slot;
        self.occupied[index_of(pos)] = true;
        self.grid.insert(slot, pos);
    }

    /// 죽은 몬스터를 맵에서 뺀다.
    pub fn remove(&mut self, slot: u16, respawn_at: u32) {
        let monster = &mut self.all[usize::from(slot)];
        monster.mood = Mood::Dead { respawn_at };
        self.slot_of[usize::from(monster.id)] = NO_SLOT;
        self.occupied[index_of(monster.pos)] = false;
        self.grid.remove(slot, monster.pos);
        self.traces[usize::from(slot)] = Trace::Still;
        self.fallen.push(slot);
    }

    /// 이번 틱에 죽은 몬스터를 보이는 목록에서 뺀다. `Death`로 이미 알렸으므로 `Leave`는 없다.
    pub fn forget_dead(&mut self) {
        for slot in self.fallen.drain(..) {
            self.views.remove_target(slot, |_| {});
        }
    }

    /// 나간 사람을 잊는다. 번호는 언젠가 다른 사람이 물려받는다.
    pub fn forget_player(&mut self, id: u16) {
        for monster in &mut self.all {
            monster.damage.retain(|(player, _)| *player != id);
        }
    }

    fn walk(&mut self, slot: u16, dir: u8, now: u32) {
        let monster = &mut self.all[usize::from(slot)];
        let from = monster.pos;
        let to = from.step(dir).expect("routes stay on the map");
        monster.pos = to;
        monster.dir = dir;
        monster.moved_at = Some(now);
        self.occupied[index_of(from)] = false;
        self.occupied[index_of(to)] = true;
        self.grid.relocate(slot, from, to);
        self.show(slot, now);
    }

    fn face(&mut self, slot: u16, to: Pos, now: u32) {
        let monster = &mut self.all[usize::from(slot)];
        if let Some(dir) = monster.pos.toward(to).filter(|&dir| dir != monster.dir) {
            monster.dir = dir;
            self.show(slot, now);
        }
    }

    fn show(&mut self, slot: u16, now: u32) {
        let monster = &mut self.all[usize::from(slot)];
        monster.settle_at = Some(now + SETTLE_TICKS);
        self.traces[usize::from(slot)] = Trace::moved(monster.id, monster.pos, monster.dir);
    }

    fn settle(&mut self, slot: u16, now: u32) {
        let monster = &mut self.all[usize::from(slot)];
        // 쉬느라 때를 놓쳤을 수 있으므로 지난 것도 알린다.
        if monster.settle_at.is_some_and(|at| at <= now) {
            monster.settle_at = None;
            self.traces[usize::from(slot)] = Trace::settled(monster.id, monster.pos, monster.dir);
        }
    }
}

/// 몬스터가 있어도 되는 칸인지.
pub(crate) fn can_stand(map: &Map, pos: Pos) -> bool {
    map.is_walkable(pos) && zone_at(pos) != Zone::Town
}

impl World {
    /// 다시 나올 때가 된 몬스터를 내보내고, 근처에 사람이 있는 몬스터를 움직인다.
    pub(crate) fn run_monsters(&mut self) {
        let now = self.tick;
        for slot in 0..self.monsters.all.len() as u16 {
            let monster = &self.monsters.all[usize::from(slot)];
            if let Mood::Dead { respawn_at } = monster.mood {
                if respawn_at <= now {
                    self.respawn(slot);
                }
                continue;
            }
            if self.grid.around(monster.pos).next().is_none() {
                continue;
            }
            let (mood, frozen) = (monster.mood, now < monster.frozen_until);
            self.monsters.settle(slot, now);
            match mood {
                _ if frozen => {}
                Mood::Idle => self.idle(slot),
                Mood::Chase => self.chase(slot),
                Mood::Return => self.go_home(slot),
                Mood::Dead { .. } => unreachable!("handled above"),
            }
        }
    }

    /// 자기 자리 근처의 빈칸에 나온다. 빈칸이 없으면 다음 틱에 다시 찾는다.
    fn respawn(&mut self, slot: u16) {
        let monster = &self.monsters.all[usize::from(slot)];
        let (home, kind) = (monster.home.pos, &self.data.monsters[monster.kind]);
        let open: Vec<Pos> = square(home, RESPAWN_SPREAD)
            .filter(|&pos| zone_at(pos) == kind.zone && self.monsters.is_open(&self.map, pos))
            .collect();
        if !open.is_empty() {
            let id = self.ids.take().expect("more ids than players and monsters");
            let pos = open[self.rng.below(open.len())];
            self.monsters.appear(slot, id, pos, kind, self.tick);
        }
    }

    fn idle(&mut self, slot: u16) {
        let now = self.tick;
        let monster = &self.monsters.all[usize::from(slot)];
        let kind = &self.data.monsters[monster.kind];
        if kind.aggro_range > 0
            && now >= monster.rest_until
            && (now + u32::from(slot)).is_multiple_of(NOTICE_PERIOD)
            && self.nearest_prey(slot, kind.aggro_range).is_some()
        {
            for mate in monster.home.pack.clone() {
                let mate = &mut self.monsters.all[usize::from(mate)];
                if mate.mood == Mood::Idle {
                    mate.give_chase(kind, now);
                }
            }
            return;
        }

        if now < monster.move_at {
            return;
        }
        let (pos, home, zone) = (monster.pos, monster.home.pos, kind.zone);
        let dir = self.rng.below(4) as u8;
        self.monsters.all[usize::from(slot)].move_at = now + 20 + self.rng.below(60) as u32;
        if pos.step(dir).is_some_and(|to| {
            to.distance(home) <= WANDER
                && zone_at(to) == zone
                && self.monsters.is_open(&self.map, to)
        }) {
            self.monsters.walk(slot, dir, now);
        }
    }

    fn chase(&mut self, slot: u16) {
        let now = self.tick;
        let Some(target) = self.pick_target(slot) else {
            return self.give_up(slot);
        };
        let prey = self.player(target).pos;
        let monster = &mut self.monsters.all[usize::from(slot)];
        let kind = &self.data.monsters[monster.kind];
        if monster.pos.distance(prey) <= kind.attack_range {
            if now >= monster.attack_at {
                monster.attack_at = now + kind.attack_ticks;
                // 때리느라 멈칫하는 사이에 달아날 틈이 생긴다.
                monster.move_at = monster.move_at.max(now + kind.move_ticks);
                self.monsters.face(slot, prey, now);
                self.hurt_player(slot, target);
            }
            return;
        }
        if now < monster.move_at {
            return;
        }
        monster.move_at = now + kind.move_ticks;

        let (from, home, reach) = (monster.pos, monster.home.pos, kind.attack_range);
        let open = |pos| self.monsters.is_open(&self.map, pos);
        let route = self.paths.search(home, from, prey, reach, open);
        if !route.complete {
            // 다른 몬스터에 막힌 것이면 기다리고, 지형 때문에 더 다가갈 수 없으면 포기한다.
            // 물 건너에서 마음 놓고 쏘지 못하게 한다.
            let land = |pos| can_stand(&self.map, pos);
            let ideal = self.paths.search(home, from, prey, reach, land);
            if !ideal.complete && ideal.dir.is_none() {
                return self.give_up(slot);
            }
        }
        if let Some(dir) = route.dir {
            self.monsters.walk(slot, dir, now);
            if self.monsters.all[usize::from(slot)].pos.distance(home) > LEASH {
                self.give_up(slot);
            }
        }
    }

    fn go_home(&mut self, slot: u16) {
        let now = self.tick;
        let monster = &mut self.monsters.all[usize::from(slot)];
        if now < monster.move_at {
            return;
        }
        monster.move_at = now + self.data.monsters[monster.kind].move_ticks;
        let (from, home) = (monster.pos, monster.home.pos);
        let open = |pos| self.monsters.is_open(&self.map, pos);
        match self.paths.search(home, from, home, 0, open).dir {
            Some(dir) => self.monsters.walk(slot, dir, now),
            // 자기 자리에 다른 몬스터가 서 있으면 그 옆이면 된다.
            None if from.distance(home) <= WANDER => {
                let monster = &mut self.monsters.all[usize::from(slot)];
                monster.mood = Mood::Idle;
                monster.rest_until = now + REST_TICKS;
            }
            None => {}
        }
    }

    /// 추격을 포기하고 체력을 모두 채운다.
    fn give_up(&mut self, slot: u16) {
        let monster = &mut self.monsters.all[usize::from(slot)];
        let kind = &self.data.monsters[monster.kind];
        monster.mood = Mood::Return;
        monster.damage.clear();
        let healed = kind.hp - monster.hp;
        if healed > 0 {
            monster.hp = kind.hp;
            let msg = ServerMsg::Hit {
                src: monster.id,
                dst: monster.id,
                amount: healed,
                kind: hit_kind::HEAL,
                hp_pct: 100,
            };
            self.events.push(Audience::seeing(Who::Monster(slot)), msg);
        }
    }

    /// 맞은 몬스터와 그 무리가 때린 사람을 쫓기 시작한다.
    pub(crate) fn provoke(&mut self, slot: u16, player: u16) {
        let now = self.tick;
        for mate in self.monsters.all[usize::from(slot)].home.pack.clone() {
            let mate = &mut self.monsters.all[usize::from(mate)];
            if mate.mood == Mood::Idle {
                let kind = &self.data.monsters[mate.kind];
                mate.give_chase(kind, now);
                mate.blame(player, 0);
                // 맞자마자 되받아치지는 않는다.
                mate.attack_at = mate.attack_at.max(now + kind.attack_ticks / 2);
            }
        }
    }

    /// 피해를 가장 많이 준 사람. 없으면, 먼저 공격하는 몬스터는 가장 가까운 사람.
    fn pick_target(&self, slot: u16) -> Option<u16> {
        let monster = &self.monsters.all[usize::from(slot)];
        let mut worst = None;
        for &(player, dealt) in &monster.damage {
            if worst.is_none_or(|(_, most)| dealt > most)
                && let Some(player) = self.slot(player)
                && self.is_prey(monster, player)
            {
                worst = Some((player, dealt));
            }
        }
        match worst {
            Some((player, _)) => Some(player),
            None if self.data.monsters[monster.kind].aggro_range > 0 => {
                self.nearest_prey(slot, u8::MAX)
            }
            None => None,
        }
    }

    /// 쫓을 수 있는 상대인지: 살아 있고, 마을 밖에 있고, 멀리 달아나지 않았다.
    fn is_prey(&self, monster: &Monster, slot: u16) -> bool {
        let player = self.player(slot);
        !player.is_dead() && zone_at(player.pos) != Zone::Town && in_sight(monster.pos, player.pos)
    }

    /// 먼저 공격할 만한 가장 가까운 사람. 자기보다 안쪽 구역에 있는 사람은 건드리지 않는다.
    /// 그러지 않으면 구역 경계의 몬스터가 초급 구역의 새내기를 쫓아온다.
    fn nearest_prey(&self, slot: u16, range: u8) -> Option<u16> {
        let monster = &self.monsters.all[usize::from(slot)];
        let zone = self.data.monsters[monster.kind].zone;
        let mut nearest: Option<(u8, u16)> = None;
        for entry in self.grid.around(monster.pos) {
            let distance = entry.pos.distance(monster.pos);
            if distance <= range
                && nearest.is_none_or(|(best, _)| distance < best)
                && zone_at(entry.pos) as u8 >= zone as u8
                && self.is_prey(monster, entry.slot)
            {
                nearest = Some((distance, entry.slot));
            }
        }
        nearest.map(|(_, player)| player)
    }
}

/// `center`에서 `radius` 안의 칸들. 맵 밖은 뺀다.
pub(crate) fn square(center: Pos, radius: u8) -> impl Iterator<Item = Pos> {
    let span = move |at: u8| at.saturating_sub(radius)..=at.saturating_add(radius);
    span(center.y).flat_map(move |y| span(center.x).map(move |x| Pos::new(x, y)))
}

#[cfg(test)]
pub(crate) mod tests {
    use protocol::dir::{DOWN, LEFT, RIGHT, UP};

    use super::*;
    use crate::world::testing::{Sim, hits};

    const INK: u8 = 1;
    const GOBLIN: u8 = 4;
    const CAIRN: u8 = 6;
    const FOX: u8 = 7;
    /// 처음 나온 몬스터가 먼저 공격하지 않는 시간이 지나도록.
    const SETTLED: u32 = REST_TICKS + NOTICE_PERIOD;

    fn kind(id: u8) -> Kind {
        let kinds = crate::data::GameData::load().monsters;
        kinds.into_iter().find(|kind| kind.id == id).unwrap()
    }

    fn mood(sim: &Sim) -> Mood {
        sim.monster(0).mood
    }

    /// 몬스터가 `slot`번 자리에서 `ticks` 동안 서 있던 칸들.
    fn trail(sim: &mut Sim, slot: usize, ticks: u32) -> Vec<Pos> {
        let mut trail = vec![sim.monster(slot).pos];
        for _ in 0..ticks {
            sim.advance();
            trail.push(sim.monster(slot).pos);
        }
        trail.dedup();
        trail
    }

    #[test]
    fn sleeps_until_someone_comes_near() {
        let mut sim = Sim::with_monsters(&[(INK, 90, 90)]);
        let far = sim.join_at("가", 150, 90);
        assert_eq!(trail(&mut sim, 0, 600).len(), 1);
        sim.leave(far);
        sim.join_at("나", 95, 90);
        assert!(trail(&mut sim, 0, 600).len() > 1);
    }

    #[test]
    fn wanders_around_home_inside_its_zone() {
        // 초급 구역의 왼쪽 위 모서리.
        let mut sim = Sim::with_monsters(&[(INK, 73, 73)]);
        sim.join_at("가", 80, 80);
        let mut seen = std::collections::HashSet::new();
        for pos in trail(&mut sim, 0, 20_000) {
            assert!(pos.distance(Pos::new(73, 73)) <= 3);
            assert_eq!(zone_at(pos), Zone::Beginner);
            seen.insert(pos);
        }
        assert!(seen.len() > 8, "{seen:?}");
    }

    #[test]
    fn reappears_near_home_inside_its_zone() {
        // 초급 구역과 맞닿은 중급 구역.
        let home = Pos::new(72, 90);
        let mut sim = Sim::with_monsters(&[(GOBLIN, home.x, home.y)]);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..500 {
            let id = sim.monster(0).id;
            sim.world.monsters.remove(0, 0);
            sim.world.ids.give_back(id);
            sim.world.respawn(0);
            let pos = sim.monster(0).pos;
            assert!(pos.distance(home) <= 2);
            assert_eq!(zone_at(pos), Zone::Middle);
            seen.insert(pos);
        }
        assert_eq!(seen.len(), 15);
    }

    #[test]
    fn beginner_monsters_only_strike_back() {
        let mut sim = Sim::with_monsters(&[(INK, 91, 90)]);
        sim.world.monsters.all[0].move_at = u32::MAX;
        let id = sim.join_as("가", 0, 10, 90, 90);
        for _ in 0..300 {
            assert!(hits(&sim.tick(id)).is_empty());
        }
        let target = sim.monster(0).id;
        for _ in 0..40 {
            sim.world.monsters.all[0].hp = 56;
            sim.attack(id, target);
            if hits(&sim.tick(id)).iter().any(|hit| hit.0 == target) {
                return;
            }
        }
        panic!("맞아도 반격하지 않는다");
    }

    #[test]
    fn strikes_back_half_an_interval_after_the_first_blow() {
        let mut sim = Sim::with_monsters(&[(FOX, 21, 20)]);
        let id = sim.join_as("가", 0, 30, 20, 20);
        let target = sim.monster(0).id;
        sim.attack(id, target);
        assert_eq!(hits(&sim.tick(id))[0].0, id);
        for _ in 1..kind(FOX).attack_ticks / 2 {
            assert!(hits(&sim.tick(id)).is_empty());
        }
        assert_eq!(hits(&sim.tick(id))[0].0, target);
    }

    #[test]
    fn comes_running_one_step_after_the_first_blow() {
        let mut sim = Sim::with_monsters(&[(INK, 95, 90)]);
        let id = sim.join_as("가", 1, 1, 90, 90);
        sim.advance();
        // 어슬렁거리다 한참 쉬는 중이다.
        sim.world.monsters.all[0].move_at = u32::MAX;
        let target = sim.monster(0).id;
        sim.attack(id, target);
        assert_eq!(hits(&sim.tick(id)).len(), 1);
        sim.advance_by(kind(INK).move_ticks - 1);
        assert_eq!(sim.monster(0).pos, Pos::new(95, 90));
        sim.advance();
        assert_eq!(sim.monster(0).pos, Pos::new(94, 90));
    }

    #[test]
    fn others_attack_first_within_their_range() {
        let range = kind(GOBLIN).aggro_range;
        for (distance, noticed) in [(range, true), (range + 1, false)] {
            let mut sim = Sim::with_monsters(&[(GOBLIN, 60, 60)]);
            sim.world.monsters.all[0].move_at = u32::MAX;
            sim.join_as("가", 0, 30, 60 - distance, 60);
            sim.advance_by(SETTLED);
            assert_eq!(mood(&sim) == Mood::Chase, noticed, "{distance}칸");
        }
    }

    #[test]
    fn nobody_is_attacked_first_in_an_easier_zone_than_the_monsters_own() {
        // 중급 구역의 몬스터 코앞, 초급 구역 안.
        let mut sim = Sim::with_monsters(&[(GOBLIN, 72, 90)]);
        let id = sim.join_as("가", 0, 30, 73, 90);
        for _ in 0..300 {
            assert!(hits(&sim.tick(id)).is_empty());
        }
        // 먼저 건드리면 구역을 가리지 않는다.
        sim.world.provoke(0, id);
        assert_eq!(mood(&sim), Mood::Chase);
        let hurt = (0..100).any(|_| !hits(&sim.tick(id)).is_empty());
        assert!(hurt);
    }

    #[test]
    fn follows_and_hits_at_its_own_pace() {
        let kind = kind(FOX);
        let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
        let id = sim.join_as("가", 0, 30, 26, 20);
        sim.player(id).stats.def = 1000;
        sim.advance_by(REST_TICKS - 1);
        assert_eq!(mood(&sim), Mood::Idle, "나오자마자 덤비지는 않는다");
        let (mut walked, mut struck) = (Vec::new(), Vec::new());
        let mut at = sim.monster(0).pos;
        for tick in 0..100 {
            let msgs = sim.tick(id);
            if sim.monster(0).pos != at {
                at = sim.monster(0).pos;
                walked.push(tick);
            }
            struck.extend(hits(&msgs).iter().map(|_| tick));
        }
        assert_eq!(at, Pos::new(25, 20), "옆 칸에서 멈춘다");
        assert_eq!(walked.len(), 5);
        assert!(walked.windows(2).all(|w| w[1] - w[0] == kind.move_ticks));
        assert!(struck.len() >= 4);
        assert!(struck.windows(2).all(|w| w[1] - w[0] == kind.attack_ticks));
        assert_eq!(sim.monster(0).dir, RIGHT);
    }

    #[test]
    fn walks_around_a_wall() {
        let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
        for y in 17..=23 {
            sim.wall(23, y);
        }
        let id = sim.join_as("가", 0, 30, 26, 20);
        let trail = trail(&mut sim, 0, 100);
        assert_eq!(trail.last().unwrap().distance(sim.player(id).pos), 1);
        assert!(trail.iter().any(|pos| pos.y < 17 || pos.y > 23));
    }

    /// 몬스터를 화나게 한 뒤 계속 달아난다.
    fn lead_away(sim: &mut Sim, id: u16, dir: u8, ticks: u32) {
        sim.world.provoke(0, id);
        for seq in 0..ticks {
            sim.step(id, seq as u16, dir);
            sim.advance();
            if mood(sim) != Mood::Chase {
                return;
            }
        }
        panic!("끝까지 쫓아온다");
    }

    #[test]
    fn gives_up_beyond_twelve_tiles_and_heals_on_the_way_home() {
        let home = Pos::new(20, 20);
        let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
        let id = sim.join_as("가", 1, 30, 21, 20);
        sim.player(id).stats.def = 1000;
        sim.world.monsters.all[0].hp = 100;
        lead_away(&mut sim, id, RIGHT, 200);
        let max_hp = kind(FOX).hp;
        let monster = sim.monster(0);
        let target = monster.id;
        assert_eq!(monster.pos.distance(home), 13);
        assert_eq!((monster.mood, monster.hp), (Mood::Return, max_hp));
        assert!(monster.damage.is_empty(), "예전에 때린 사람은 잊는다");
        assert_eq!(
            hits(sim.last(id)),
            [(target, target, max_hp - 100, hit_kind::HEAL, 100)]
        );

        // 돌아가는 동안은 공격도, 범위 스킬도 맞지 않는다.
        sim.attack(id, target);
        sim.skill(id, 1, target);
        assert!(hits(&sim.tick(id)).is_empty());
        assert!(
            sim.world
                .monsters
                .hittable(sim.monster(0).pos, 1)
                .is_empty()
        );
        // 멀리 떨어지지 않게 따라가 준다.
        for seq in 1000..1020 {
            sim.step(id, seq, LEFT);
            sim.advance_by(3);
        }
        assert_eq!(mood(&sim), Mood::Idle);
        assert!(sim.monster(0).pos.distance(home) <= WANDER);
    }

    #[test]
    fn settles_next_to_home_when_someone_else_took_it() {
        let mut sim = Sim::with_monsters(&[(FOX, 20, 20), (FOX, 22, 20)]);
        let id = sim.join_as("가", 0, 30, 25, 20);
        sim.player(id).stats.def = 1000;
        sim.world.monsters.all[1].frozen_until = u32::MAX;
        lead_away(&mut sim, id, RIGHT, 200);
        for _ in 0..2 {
            sim.world.monsters.walk(1, LEFT, 0);
        }
        for seq in 1000..1020 {
            sim.step(id, seq, LEFT);
            sim.advance_by(3);
        }
        assert_eq!(sim.monster(1).pos, Pos::new(20, 20));
        assert_ne!(mood(&sim), Mood::Return);
        check_tiles(&sim.world);
    }

    #[test]
    fn town_is_a_refuge() {
        let mut sim = Sim::with_monsters(&[(INK, 101, 120)]);
        let id = sim.join_as("가", 0, 30, 103, 120);
        sim.advance();
        sim.world.provoke(0, id);
        sim.step(id, 1, RIGHT);
        for _ in 0..200 {
            assert!(hits(&sim.tick(id)).is_empty());
            assert_ne!(zone_at(sim.monster(0).pos), Zone::Town);
        }
        assert_ne!(mood(&sim), Mood::Chase);
    }

    #[test]
    fn chases_whoever_hurt_it_most() {
        let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
        let near = sim.join_as("가", 0, 30, 21, 20);
        let strong = sim.join_as("나", 0, 30, 24, 20);
        let slot = |sim: &Sim, id| sim.world.slot(id);
        sim.advance();
        assert_eq!(
            sim.world.pick_target(0),
            slot(&sim, near),
            "가장 가까운 사람"
        );
        sim.world.monsters.all[0].blame(near, 10);
        sim.world.monsters.all[0].blame(strong, 20);
        assert_eq!(sim.world.pick_target(0), slot(&sim, strong));
        sim.player(strong).revive_at = Some(u32::MAX);
        assert_eq!(sim.world.pick_target(0), slot(&sim, near));
        sim.leave(near);
        assert_eq!(sim.world.pick_target(0), None);
    }

    #[test]
    fn cannot_be_shot_safely_from_where_it_cannot_go() {
        let mut sim = Sim::with_monsters(&[(CAIRN, 50, 50)]);
        // 벽으로 둘러싸인 곳에서 쏜다.
        let nest = Pos::new(55, 50);
        for pos in square(nest, 2).filter(|pos| pos.distance(nest) == 2) {
            sim.wall(pos.x, pos.y);
        }
        let id = sim.join_as("가", 1, 30, 55, 50);
        sim.player(id).stats.atk = 20;
        let mut healed = false;
        for _ in 0..200 {
            let target = sim.monster(0).id;
            sim.attack(id, target);
            let msgs = sim.tick(id);
            healed |= hits(&msgs).iter().any(|hit| hit.3 == hit_kind::HEAL);
        }
        assert!(healed);
    }

    #[test]
    fn a_pack_fights_together() {
        let home = |x, pack| Home {
            kind: usize::from(FOX) - 1,
            pos: Pos::new(x, 20),
            pack,
        };
        let homes = vec![home(20, 0..2), home(22, 0..2), home(24, 2..3)];
        let mut sim = Sim::with_homes(homes.clone());
        let id = sim.join_as("가", 1, 1, 24, 17);
        let target = sim.monster(0).id;
        sim.attack(id, target);
        assert_eq!(hits(&sim.tick(id)).len(), 1);
        assert_eq!(sim.monster(1).mood, Mood::Chase);
        assert_eq!(sim.monster(1).damage, [(id, 0)]);
        assert_eq!(sim.monster(2).mood, Mood::Idle, "다른 무리");

        // 한 마리의 눈에만 띄어도 함께 온다.
        let mut sim = Sim::with_homes(homes);
        let range = kind(FOX).aggro_range;
        for monster in &mut sim.world.monsters.all {
            monster.move_at = u32::MAX;
        }
        sim.join_as("가", 0, 30, 20 - range, 20);
        sim.advance_by(SETTLED);
        assert_eq!(sim.monster(1).mood, Mood::Chase);
        assert_eq!(sim.monster(2).mood, Mood::Idle);
    }

    #[test]
    fn a_mob_never_shares_a_tile() {
        let spots: Vec<_> = square(Pos::new(20, 20), 3)
            .map(|p| (FOX, p.x, p.y))
            .collect();
        let mut sim = Sim::with_monsters(&spots);
        let id = sim.join_as("가", 0, 30, 26, 20);
        sim.player(id).stats.def = 1000;
        for seq in 0..400 {
            sim.player(id).hp = 100;
            sim.step(id, seq, [RIGHT, UP, LEFT, DOWN][usize::from(seq / 40 % 4)]);
            sim.advance();
            check_tiles(&sim.world);
        }
    }

    #[test]
    fn the_last_step_is_told_again() {
        let mut sim = Sim::with_monsters(&[(FOX, 20, 20)]);
        let id = sim.join_as("가", 0, 30, 26, 20);
        sim.player(id).stats.def = 1000;
        let mut told = Vec::new();
        for _ in 0..100 {
            sim.world.tick(|_, output| {
                if let Some(frame) = output.stream_frame() {
                    let (tick, msgs) = protocol::decode_frame(&frame).unwrap();
                    told.extend(msgs.into_iter().filter_map(|msg| match msg {
                        ServerMsg::Moves { moves } => Some((tick, moves)),
                        _ => None,
                    }));
                }
            });
        }
        let monster = sim.monster(0);
        let (tick, moves) = told.last().unwrap();
        assert_eq!(monster.moved_at.unwrap() + SETTLE_TICKS, *tick);
        assert_eq!((moves[0].id, moves[0].x), (monster.id, monster.pos.x));
    }

    /// 몬스터의 자리에 대해 언제나 맞아야 하는 것.
    pub(crate) fn check_tiles(world: &World) {
        let alive = || {
            let all = world.monsters.all.iter();
            all.filter(|m| !matches!(m.mood, Mood::Dead { .. }))
        };
        let mut tiles: Vec<usize> = alive().map(|m| index_of(m.pos)).collect();
        for monster in alive() {
            assert!(can_stand(&world.map, monster.pos), "{:?}", monster.pos);
            assert!(monster.hp > 0);
            assert!(monster.hp <= world.data.monsters[monster.kind].hp);
            assert!(monster.pos.distance(monster.home.pos) <= LEASH + 1);
            assert_eq!(monster.mood == Mood::Return, !monster.can_be_hurt());
            assert!(world.monsters.find(monster.id).is_some());
        }
        tiles.sort_unstable();
        assert!(tiles.windows(2).all(|w| w[0] != w[1]), "한 칸에 둘");
        let occupied = world.monsters.occupied.iter().filter(|&&on| on).count();
        assert_eq!(occupied, tiles.len());
    }
}
