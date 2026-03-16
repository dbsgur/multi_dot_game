use std::ops::Range;

use crate::data::GameData;
use crate::data::monster::Kind;
use crate::map::{MAP_SIZE, Map, Pos, index_of};
use crate::monster::square;
use crate::rng::Rng;
use crate::zone::zone_at;

/// 몬스터 한 마리가 나오는 자리.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Home {
    /// `GameData::monsters`의 순서.
    pub kind: usize,
    pub pos: Pos,
    /// 함께 덤비는 무리의 자리 번호들. 혼자여도 자신은 들어 있다.
    pub pack: Range<u16>,
}

/// 처음에는 이만큼 띄워 놓아 보고, 다 들어가지 않으면 좁힌다.
const WIDEST_GAP: u8 = 8;
/// 무리는 첫 마리에서 이 거리 안에 모여 나온다.
const PACK_SPREAD: u8 = 2;
/// 제단에서 이 거리 안은 보스의 자리라 다른 몬스터가 나오거나 어슬렁거리지 않는다.
const ALTAR_RADIUS: u8 = 10;

pub(crate) fn is_near_altar(data: &GameData, pos: Pos) -> bool {
    pos.distance(data.boss.altar()) <= ALTAR_RADIUS
}

/// 종류마다 자기 구역 안에 `count`마리의 자리를 고른다. 같은 구역에서는 약한 종류일수록
/// 마을에 가깝다. 자리가 모자라면 들어가는 만큼만 놓는다.
pub(crate) fn place(map: &Map, data: &GameData, rng: &mut Rng) -> Vec<Home> {
    let kinds = &data.monsters;
    let mut land = map.reachable();
    land.retain(|&pos| !zone_at(pos).is_safe() && !is_near_altar(data, pos));
    rng.shuffle(&mut land);

    let mut placer = Placer {
        free: vec![false; MAP_SIZE * MAP_SIZE],
        nearest: vec![u8::MAX; MAP_SIZE * MAP_SIZE],
        homes: Vec::new(),
    };
    for &pos in &land {
        placer.free[index_of(pos)] = true;
    }
    for (index, kind) in kinds.iter().enumerate().filter(|(_, k)| k.count > 0) {
        let zone: Vec<Pos> = land
            .iter()
            .copied()
            .filter(|&pos| zone_at(pos) == kind.zone)
            .collect();
        let peers = || {
            let placed = kinds.iter().filter(|peer| peer.count > 0);
            placed.filter(|peer| peer.zone == kind.zone)
        };
        let rank = peers()
            .filter(|peer| (peer.level, peer.id) < (kind.level, kind.id))
            .count();
        let ring = ring(&zone, rank, peers().count());

        let mut left = kind.count;
        for gap in (1..=WIDEST_GAP).rev() {
            left = placer.fill(&ring, index, kind, left, gap);
        }
        placer.fill(&zone, index, kind, left, 1);
    }
    placer.homes
}

/// 구역을 마을에서 먼 정도로 `of`등분했을 때 안쪽에서 `rank`번째 띠.
fn ring(zone: &[Pos], rank: usize, of: usize) -> Vec<Pos> {
    let depths = || zone.iter().map(|&pos| depth(pos));
    let (Some(min), Some(max)) = (depths().min(), depths().max()) else {
        return Vec::new();
    };
    let width = max - min + 1;
    zone.iter()
        .copied()
        .filter(|&pos| (depth(pos) - min) * of / width == rank)
        .collect()
}

/// 맵 한가운데에서 떨어진 정도. 구역의 경계는 모두 한가운데를 둘러싼 정사각형이다.
fn depth(pos: Pos) -> usize {
    let off = |at: u8| (2 * usize::from(at)).abs_diff(MAP_SIZE - 1) / 2;
    off(pos.x).max(off(pos.y))
}

struct Placer {
    /// 아직 아무도 쓰지 않는, 걸어서 갈 수 있는 칸.
    free: Vec<bool>,
    /// 가장 가까운 자리까지의 거리. `WIDEST_GAP`보다 먼 칸은 재지 않고 `u8::MAX`로 둔다.
    nearest: Vec<u8>,
    homes: Vec<Home>,
}

impl Placer {
    /// 이미 놓인 자리에서 `gap`칸 이상 떨어진 칸에 놓고, 못 놓은 수를 돌려준다.
    fn fill(&mut self, tiles: &[Pos], index: usize, kind: &Kind, count: usize, gap: u8) -> usize {
        let mut left = count;
        if left == 0 {
            return 0;
        }
        for &pos in tiles {
            if left == 0 {
                break;
            }
            if self.nearest[index_of(pos)] < gap {
                continue;
            }
            let size = kind.group.min(left);
            let mut pack = vec![pos];
            pack.extend(
                square(pos, PACK_SPREAD)
                    .filter(|&near| {
                        near != pos && zone_at(near) == kind.zone && self.free[index_of(near)]
                    })
                    .take(size - 1),
            );
            if pack.len() < size {
                continue;
            }
            let first = self.homes.len() as u16;
            for pos in pack {
                self.take(pos);
                self.homes.push(Home {
                    kind: index,
                    pos,
                    pack: first..first + size as u16,
                });
            }
            left -= size;
        }
        left
    }

    /// 칸 하나를 쓰고, 둘레의 칸에 여기까지의 거리를 적는다.
    fn take(&mut self, pos: Pos) {
        self.free[index_of(pos)] = false;
        for near in square(pos, WIDEST_GAP - 1) {
            let nearest = &mut self.nearest[index_of(near)];
            *nearest = (*nearest).min(pos.distance(near));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zone::Zone;

    const WATER: u8 = 4;

    fn placed(bytes: &[u8], seed: u64) -> (Map, &'static [Kind], Vec<Home>) {
        let map = Map::load(bytes).unwrap();
        let data = GameData::load();
        let homes = place(&map, data, &mut Rng::new(seed));
        (map, &data.monsters, homes)
    }

    /// 종류마다 마리 수.
    fn counts(kinds: &[Kind], homes: &[Home]) -> Vec<usize> {
        (0..kinds.len())
            .map(|kind| homes.iter().filter(|home| home.kind == kind).count())
            .collect()
    }

    #[test]
    fn the_real_map_is_fully_populated() {
        let bytes =
            std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/map.bin")).unwrap();
        for seed in 0..3 {
            let (map, kinds, homes) = placed(&bytes, seed);
            let wanted: Vec<usize> = kinds.iter().map(|kind| kind.count).collect();
            assert_eq!(counts(kinds, &homes), wanted);
            check(&map, kinds, &homes);

            for zone in ["beginner", "middle", "advanced"].map(|key| Zone::named(key).unwrap()) {
                let mut depths: Vec<(u8, usize)> = Vec::new();
                let own = |k: &Kind| k.zone == zone && k.count > 0;
                for (index, kind) in kinds.iter().enumerate().filter(|(_, k)| own(k)) {
                    let own = homes.iter().filter(|home| home.kind == index);
                    let sum: usize = own.map(|home| depth(home.pos)).sum();
                    depths.push((kind.level, sum / kind.count));
                }
                depths.sort_unstable();
                assert!(depths.is_sorted_by_key(|d| d.1), "{zone:?} {depths:?}");
            }
        }
    }

    fn check(map: &Map, kinds: &[Kind], homes: &[Home]) {
        let reachable: std::collections::HashSet<Pos> = map.reachable().into_iter().collect();
        let mut seen = std::collections::HashSet::new();
        for (slot, home) in homes.iter().enumerate() {
            let kind = &kinds[home.kind];
            assert!(reachable.contains(&home.pos));
            assert_eq!(zone_at(home.pos), kind.zone);
            assert!(!kind.is_boss());
            assert!(
                home.pos.distance(Pos::new(228, 236)) > 10,
                "제단은 비워 둔다"
            );
            assert!(seen.insert(home.pos), "한 자리에 둘");
            assert!(home.pack.contains(&(slot as u16)));
            assert!(home.pack.len() <= kind.group);
            let first = &homes[usize::from(home.pack.start)];
            assert_eq!((first.kind, &first.pack), (home.kind, &home.pack));
            assert!(home.pos.distance(first.pos) <= PACK_SPREAD);
        }
    }

    #[test]
    fn a_cramped_map_gets_as_many_as_fit() {
        // 마을에서 왼쪽으로 난 길 하나와, 갈 수 없는 섬이 전부다.
        let mut bytes = vec![WATER; MAP_SIZE * MAP_SIZE];
        for x in 60..=128 {
            bytes[index_of(Pos::new(x, 128))] = 0;
        }
        for pos in square(Pos::new(10, 10), 5) {
            bytes[index_of(pos)] = 0;
        }
        let (map, kinds, homes) = placed(&bytes, 1);
        check(&map, kinds, &homes);
        let beginner = homes
            .iter()
            .filter(|h| Some(zone_at(h.pos)) == Zone::named("beginner"));
        assert_eq!(beginner.count(), 104 - 73);
        assert_eq!(counts(kinds, &homes)[6..], [0, 0, 0, 0]);
    }
}
