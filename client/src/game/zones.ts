import zoneData from '@shared/data/zones.json' with { type: 'json' };

/** 왼쪽, 위, 오른쪽, 아래. 양 끝을 포함한다. */
export type Rect = readonly [number, number, number, number];

export interface Zone {
  id: number;
  key: string;
  /** 어려운 순서. */
  rank: number;
  /** 몬스터가 들어오지 못하고 싸울 수 없는 곳. */
  safe: boolean;
  rects: readonly Rect[];
  name: string;
  detail: string;
  /** 여기 몬스터에 맞서려면 있어야 할 레벨. */
  level: number;
  /** 이 구역이 든 큰 땅의 이름. */
  realm: string;
  /** 권하는 환생 횟수. 바깥 사냥터에만 있다. */
  rebirths?: number;
  /** 쓰러지면 깨어나는 안전지대. */
  home?: number;
  /** 땅에 곱하는 빛. */
  tint?: string;
}

/** 팻말의 자리와 가리키는 구역. */
export interface Sign {
  x: number;
  y: number;
  zone: number;
  arrow: string;
}

/** 앞에 있는 구역이 이긴다. 번호는 0부터 차례대로다. */
export const ZONES = zoneData.zones as unknown as readonly Zone[];
export const SIGNS: readonly Sign[] = zoneData.signs;

/** 처음 시작하는 마을의 한가운데. */
export const TOWN_CENTER = centerOf(ZONES[0]!.rects[0]!);

function centerOf([left, top, right, bottom]: Rect) {
  return { x: (left + right + 1) / 2, y: (top + bottom + 1) / 2 };
}

export function zoneIndexAt(x: number, y: number): number {
  return ZONES.findIndex(({ rects }) =>
    rects.some(([left, top, right, bottom]) => x >= left && x <= right && y >= top && y <= bottom));
}

/** 안전지대 안인지. 상점과 대장간을 쓰고 환생할 수 있는 곳이다. */
export function isInTown(x: number, y: number): boolean {
  return ZONES[zoneIndexAt(x, y)]?.safe ?? false;
}

/** 구역의 가장 약한 몬스터보다 이만큼 넘게 낮으면 몇 대 못 버틴다. */
const SAFE_GAP = 3;

export function isDangerous(zone: Zone, level: number): boolean {
  return level + SAFE_GAP < zone.level;
}

/** 팻말 위에 적는 글. */
export function signText({ zone, arrow }: Sign): string {
  const { safe, name, realm, rebirths } = ZONES[zone]!;
  return `${arrow} ${safe ? name : `${realm} · 환생 ${rebirths}번부터`}`;
}
