export interface Zone {
  name: string;
  detail: string;
  /** 가로·세로 모두 이 칸부터 이 칸까지(양 끝 포함). */
  from: number;
  to: number;
}

/** 안쪽 사각형부터 판정한다. 범위는 `docs/game-rules.md`의 맵 표와 같다. */
export const ZONES: readonly Zone[] = [
  { name: '마을', detail: '안전 구역', from: 104, to: 151 },
  { name: '초급 사냥터', detail: '1~10레벨', from: 73, to: 182 },
  { name: '중급 사냥터', detail: '11~20레벨', from: 36, to: 219 },
  { name: '고급 사냥터', detail: '21~30레벨', from: 0, to: 255 },
];

export function zoneIndexAt(x: number, y: number): number {
  return ZONES.findIndex(({ from, to }) => x >= from && x <= to && y >= from && y <= to);
}
