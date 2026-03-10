import { noise } from './noise';
import { distance } from './targeting';
import type { Player, World } from './world';

/** 남의 비는 가까운 이만큼만 그린다. 여럿이 모이면 화면이 빗줄기로 덮인다. */
export const MAX_RAINERS = 3;
const DROP_SPREAD_MS = 260;

/** 독의 비를 내리고 있는 남들 가운데 비를 그릴 가까운 사람들. */
export function rainersNear({ me, entities }: World, now: number): Player[] {
  const raining = [...entities.values()].filter(
    (entity): entity is Player => entity.kind === 'player' && entity.statuses.has('rain', now),
  );
  if (raining.length <= MAX_RAINERS) return raining;
  return raining
    .sort((a, b) => distance(me, a.motion) - distance(me, b.motion) || a.id - b.id)
    .slice(0, MAX_RAINERS);
}

/** 1초마다 한꺼번에 오는 피해를 몬스터마다 조금씩 늦춰 보이는 시간. */
export function dropDelay(id: number): number {
  return noise(id) * DROP_SPREAD_MS;
}
