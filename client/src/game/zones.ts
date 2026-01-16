export interface Zone {
  name: string;
  detail: string;
  /** 가로·세로 모두 이 칸부터 이 칸까지(양 끝 포함). */
  from: number;
  to: number;
  /** 여기 몬스터에 맞서려면 있어야 할 레벨. */
  level: number;
}

/** 안쪽 사각형부터 판정한다. 범위는 `docs/game-rules.md`의 맵 표와 같다. */
export const ZONES: readonly Zone[] = [
  { name: '마을', detail: '안전 구역', from: 104, to: 151, level: 1 },
  { name: '초급 사냥터', detail: '1~10레벨', from: 73, to: 182, level: 1 },
  { name: '중급 사냥터', detail: '11~20레벨', from: 36, to: 219, level: 11 },
  { name: '고급 사냥터', detail: '21~30레벨', from: 0, to: 255, level: 21 },
];

export function zoneIndexAt(x: number, y: number): number {
  return ZONES.findIndex(({ from, to }) => x >= from && x <= to && y >= from && y <= to);
}

export function isInTown(x: number, y: number): boolean {
  return zoneIndexAt(x, y) === 0;
}

/** 구역의 가장 약한 몬스터보다 이만큼 넘게 낮으면 몇 대 못 버틴다. */
const SAFE_GAP = 3;

export function isDangerous(zone: Zone, level: number): boolean {
  return level + SAFE_GAP < zone.level;
}
