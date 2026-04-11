use crate::data::skill::Shape;
use crate::map::Pos;
use crate::world::World;
use crate::zone::zone_at;

/// `dir`의 반대쪽. 아래와 위, 왼쪽과 오른쪽이 짝이다.
fn opposite(dir: u8) -> u8 {
    dir ^ 1
}

impl World {
    /// 이동 스킬로 지나갈 칸들. 바라보는 쪽(물러서기는 그 반대)으로 한 칸씩 가고, 걸을 수 없는
    /// 칸 앞에서 멈춘다. 몬스터와 사람은 걸을 때처럼 길을 막지 않는다.
    fn stride(&self, slot: u16, shape: Shape) -> impl Iterator<Item = Pos> {
        let player = self.player(slot);
        let (dir, size) = match shape {
            Shape::Step(size) => (player.dir, size),
            Shape::Backstep(size) => (opposite(player.dir), size),
            _ => (player.dir, 0),
        };
        let open = |at: &Pos| self.map.is_walkable(*at);
        let path = std::iter::successors(Some(player.pos), move |at| at.step(dir).filter(open));
        path.skip(1).take(size.into())
    }

    /// 이동 스킬로 설 칸. 한 칸도 못 가면 `None`.
    pub(super) fn stride_end(&self, slot: u16, shape: Shape) -> Option<Pos> {
        self.stride(slot, shape).last()
    }

    /// 이동 스킬로 옮겨 간다. 바라보는 쪽은 그대로고, 지나는 칸은 걸어서 들어선 것으로 친다.
    pub(super) fn stride_to(&mut self, slot: u16, shape: Shape, to: Pos) {
        let path: Vec<Pos> = self.stride(slot, shape).collect();
        let player = self.player_mut(slot);
        for at in path {
            player.visit(zone_at(at));
        }
        self.leap(slot, to, None);
    }
}

#[cfg(test)]
mod tests;
