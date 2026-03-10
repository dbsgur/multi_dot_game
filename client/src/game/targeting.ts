import type { Entity, Monster } from './world';

interface Spot {
  x: number;
  y: number;
}

/** 가로·세로 차이 중 큰 값. 서버가 사거리를 재는 방법과 같다. */
export function distance(a: Spot, b: Spot): number {
  return Math.max(Math.abs(a.x - b.x), Math.abs(a.y - b.y));
}

/** 화면 전체를 때리는 스킬이 닿는 거리. 화면이 보여 줄 수 있는 가장 넓은 범위의 절반이다. */
export const SCREEN = { x: 32, y: 16 };

/** `from`이 가운데에 있는 화면에 `to`가 드는지. `half`를 주지 않으면 화면 전체를 때리는 스킬이 닿는지. */
export function isOnScreenOf(from: Spot, to: Spot, half: Spot = SCREEN): boolean {
  return Math.abs(to.x - from.x) <= half.x && Math.abs(to.y - from.y) <= half.y;
}

/** 가장 가까운 몬스터. 거리가 같으면 번호가 작은 쪽이라 프레임마다 바뀌지 않는다. */
export function nearest(
  entities: Iterable<Entity>,
  from: Spot,
  accepts: (monster: Monster) => boolean,
): Monster | null {
  let best: Monster | null = null;
  for (const entity of entities) {
    if (entity.kind !== 'monster' || !accepts(entity)) continue;
    if (!best || compare(from, entity, best) < 0) best = entity;
  }
  return best;
}

/** `current`보다 한 단계 먼 몬스터. 더 없으면 가장 가까운 것으로 돌아간다. */
export function nextNearest(
  entities: Iterable<Entity>,
  from: Spot,
  current: Monster | null,
  accepts: (monster: Monster) => boolean,
): Monster | null {
  const all = [...entities];
  const farther =
    current && nearest(all, from, (monster) => accepts(monster) && compare(from, monster, current) > 0);
  return farther ?? nearest(all, from, accepts);
}

function compare(from: Spot, a: Monster, b: Monster): number {
  return distance(from, a.motion) - distance(from, b.motion) || a.id - b.id;
}
