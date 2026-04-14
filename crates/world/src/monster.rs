mod hunt;

use protocol::ServerMsg;

use crate::data::monster::Kind;
use crate::grid::Grid;
use crate::help::HelpMarks;
use crate::map::{Map, Pos, TILES, index_of};
use crate::movement::SETTLE_TICKS;
use crate::output::Trace;
use crate::player::percent;
use crate::spawn::Home;
use crate::status::Statuses;
use crate::view::{MONSTER_VIEW_CAP, Views};
use crate::world::NO_SLOT;
use crate::zone::zone_at;

/// 나온 자리에서 이보다 멀어지면 추격을 포기한다.
pub(crate) const LEASH: u8 = 12;
/// 새로 나오거나 추격을 포기한 뒤 먼저 공격하지 않는 틱 수.
/// 화면에 나타나기도 전에 때리거나, 갈 수 없는 곳의 사람을 두고 오락가락하지 않게 한다.
const REST_TICKS: u32 = 20;
/// 사람이 몰린 바깥 땅에서는 이만큼 빨리 다시 나온다.
const CROWDED: u32 = 3;
/// 화면 전체를 쓰는 스킬이 가로와 세로로 닿는 칸 수. 화면이 보여 주는 가장 넓은 범위이고,
/// 화면 크기를 속여 이득을 보지 못하게 누구나 같다.
const SCREEN: [u8; 2] = [32, 16];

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
    pub hp: u32,
    pub max_hp: u32,
    pub mood: Mood,
    /// 준 사람의 번호와 실제로 깎은 체력. 0은 아직 때리지 않았지만 노리기로 한 사람이다.
    pub damage: Vec<(u16, u32)>,
    /// 이 몬스터에게 맞은 사람들의 번호.
    pub struck: Vec<u16>,
    /// 이 몬스터를 약하게 하거나 붙잡아 준 사람들.
    pub helped_by: HelpMarks,
    pub statuses: Statuses,
    pub moved_at: Option<u32>,
    pub attack_at: u32,
    pub home: Home,
    pub settle_at: Option<u32>,
    pub move_at: u32,
    /// 이 틱까지는 먼저 공격하지 않는다.
    pub rest_until: u32,
}

impl Monster {
    pub fn can_be_hurt(&self) -> bool {
        matches!(self.mood, Mood::Idle | Mood::Chase)
    }

    pub fn is_dead(&self) -> bool {
        matches!(self.mood, Mood::Dead { .. })
    }

    pub fn hp_pct(&self) -> u8 {
        percent(self.hp, self.max_hp)
    }

    pub fn enter_msg(&self, kind: &Kind) -> ServerMsg {
        ServerMsg::EnterMonster {
            id: self.id,
            kind: kind.id,
            x: self.pos.x,
            y: self.pos.y,
            dir: self.dir,
            hp_pct: self.hp_pct(),
        }
    }

    /// 쫓기 시작한다. 어슬렁거리던 간격은 버리고 한 걸음만큼만 멈칫한다.
    fn give_chase(&mut self, kind: &Kind, now: u32) {
        self.mood = Mood::Chase;
        self.move_at = self.move_at.min(now + kind.move_ticks);
    }

    pub fn blame(&mut self, player: u16, dealt: u32) {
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
    /// 종류마다, 살아 있는 수와 자리의 수.
    counts: Vec<(u16, u16)>,
    /// 이번 틱에 죽은 자리. 죽었다고 알릴 때까지는 보이는 목록에 남아 있어야 한다.
    fallen: Vec<u16>,
}

impl Monsters {
    /// 처음에는 모두 비어 있고 첫 틱에 나온다.
    pub fn new(viewers: usize, homes: Vec<Home>) -> Self {
        let count = homes.len();
        let kinds = homes.iter().map(|home| home.kind + 1).max().unwrap_or(0);
        let mut counts = vec![(0, 0); kinds];
        for home in &homes {
            counts[home.kind].1 += 1;
        }
        let all = homes
            .into_iter()
            .map(|home| Monster {
                id: 0,
                kind: home.kind,
                pos: home.pos,
                dir: protocol::dir::DOWN,
                hp: 0,
                max_hp: 0,
                mood: Mood::Dead { respawn_at: 0 },
                damage: Vec::new(),
                struck: Vec::new(),
                helped_by: HelpMarks::default(),
                statuses: Statuses::default(),
                moved_at: None,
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
            occupied: vec![false; TILES],
            counts,
            fallen: Vec::new(),
        }
    }

    /// 살아 있는 몬스터의 자리 번호.
    pub fn find(&self, id: u16) -> Option<u16> {
        Some(self.slot_of[usize::from(id)]).filter(|&slot| slot != NO_SLOT)
    }

    /// `center`에서 `radius` 안에 있는, 때릴 수 있는 몬스터들.
    pub fn hittable(&self, center: Pos, radius: u8) -> Vec<u16> {
        self.hittable_in(center, [radius, radius])
    }

    /// `center`에 선 사람의 화면에 들어오는, 때릴 수 있는 몬스터들.
    pub fn hittable_on_screen(&self, center: Pos) -> Vec<u16> {
        self.hittable_in(center, SCREEN)
    }

    /// `center`에서 가로 `across`칸, 세로 `along`칸 안에 있는, 때릴 수 있는 몬스터들.
    fn hittable_in(&self, center: Pos, [across, along]: [u8; 2]) -> Vec<u16> {
        let near = |at: Pos| {
            at.x.abs_diff(center.x) <= across.into() && at.y.abs_diff(center.y) <= along.into()
        };
        self.grid
            .around(center)
            .filter(|entry| near(entry.pos))
            .map(|entry| entry.slot)
            .filter(|&slot| self.all[usize::from(slot)].can_be_hurt())
            .collect()
    }

    /// 몬스터가 새로 디딜 수 있는 칸인지.
    pub fn is_open(&self, map: &Map, pos: Pos) -> bool {
        can_stand(map, pos) && !self.occupied[index_of(pos)]
    }

    pub fn appear(&mut self, slot: u16, id: u16, pos: Pos, kind: &Kind, now: u32) {
        let monster = &mut self.all[usize::from(slot)];
        monster.id = id;
        monster.pos = pos;
        monster.hp = kind.hp;
        monster.max_hp = kind.hp;
        monster.mood = Mood::Idle;
        monster.struck.clear();
        monster.helped_by.clear();
        monster.moved_at = None;
        monster.settle_at = None;
        monster.move_at = now + REST_TICKS;
        monster.attack_at = now;
        monster.rest_until = now + REST_TICKS;
        self.counts[monster.kind].0 += 1;
        self.slot_of[usize::from(id)] = slot;
        self.occupied[index_of(pos)] = true;
        self.grid.insert(slot, pos);
    }

    /// 지금 죽는 `slot`이 다시 나올 때까지의 틱. 바깥 땅에 사람이 몰려 그 종류가 반도 남지 않으면
    /// [`CROWDED`]배 빨리 나온다. 혼자 사냥할 때는 그만큼 줄지 않아 달라지는 것이 없다.
    pub fn wait(&self, slot: u16, kind: &Kind) -> u32 {
        let (alive, whole) = self.counts[self.all[usize::from(slot)].kind];
        // 지금 죽는 것도 아직 살아 있는 것으로 세어져 있다.
        match kind.zone.outer().is_some() && 2 * (alive - 1) < whole {
            true => (kind.respawn_ticks / CROWDED).max(1),
            false => kind.respawn_ticks,
        }
    }

    /// 죽은 몬스터를 맵에서 뺀다.
    pub fn remove(&mut self, slot: u16, respawn_at: u32) {
        let monster = &mut self.all[usize::from(slot)];
        monster.mood = Mood::Dead { respawn_at };
        monster.statuses.clear();
        self.counts[monster.kind].0 -= 1;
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
            monster.struck.retain(|player| *player != id);
        }
    }

    pub fn walk(&mut self, slot: u16, dir: u8, now: u32) {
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

    pub fn face(&mut self, slot: u16, to: Pos, now: u32) {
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

    pub fn settle(&mut self, slot: u16, now: u32) {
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
    map.is_walkable(pos) && !zone_at(pos).is_safe()
}

#[cfg(test)]
pub(crate) mod tests;
