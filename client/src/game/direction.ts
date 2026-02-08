const NAMES = ['동쪽', '남동쪽', '남쪽', '남서쪽', '서쪽', '북서쪽', '북쪽', '북동쪽'];

/** 여덟 방향 가운데 가장 가까운 이름. 화면의 아래쪽이 남쪽이다. */
export function directionTo(from: { x: number; y: number }, to: { x: number; y: number }): string {
  const turn = Math.atan2(to.y - from.y, to.x - from.x) / (Math.PI / 4);
  return NAMES[(Math.round(turn) + NAMES.length) % NAMES.length]!;
}
