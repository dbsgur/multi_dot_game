import type { World } from './world';
import { SAFE_ZONES, type Zone, zoneAt } from './zones';

export const NOT_VISITED_TEXT = '아직 가 보지 않았습니다. 한 번 걸어가면 그다음부터 바로 갈 수 있습니다.';
export const NOT_IN_SAFE_ZONE_TEXT = '안전 구역 안에서만 바로 이동할 수 있습니다.';

/** `visited`는 `Visited.zones`. 안전지대가 표에 나오는 차례대로 비트 하나씩이다. */
export function hasVisited(visited: number | null, zone: Zone): boolean {
  return (((visited ?? 0) >> SAFE_ZONES.indexOf(zone)) & 1) === 1;
}

/** 이번에 처음 간 안전지대. 접속해서 받은 것은 처음 간 것이 아니다. */
export function firstVisited(before: number | null, after: number | null): Zone | undefined {
  if (before === null) return undefined;
  return SAFE_ZONES.find((zone) => hasVisited(after, zone) && !hasVisited(before, zone));
}

/** 지금 `to`로 바로 갈 수 없는 까닭. 갈 수 있으면 null. */
export function whyNotTravel({ me, self, visited }: World, to: Zone): string | null {
  const here = zoneAt(me.x, me.y);
  if (self?.dead) return '쓰러져 있는 동안에는 이동할 수 없습니다.';
  if (here === to) return '지금 있는 곳입니다.';
  if (!hasVisited(visited, to)) return NOT_VISITED_TEXT;
  return here?.safe ? null : NOT_IN_SAFE_ZONE_TEXT;
}
