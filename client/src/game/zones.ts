import zoneData from '@shared/data/zones.json' with { type: 'json' };

/** 왼쪽, 위, 오른쪽, 아래. 양 끝을 포함한다. */
export type Rect = readonly [number, number, number, number];

export interface Zone {
  id: number;
  key: string;
  /** 이 구역이 든 큰 땅의 이름. */
  realm: string;
  /** 어려운 순서. */
  rank: number;
  /** 몬스터가 들어오지 못하고 싸울 수 없는 곳. */
  safe: boolean;
  /** 여기서 쓰러지면 깨어나는 안전지대의 번호. 없으면 가장 가까운 곳이다. */
  home?: number;
  rects: readonly Rect[];
  name: string;
  /** 이름 아래에 적는 글. 없으면 권하는 환생 횟수를 적는다. */
  detail?: string;
  /** 여기 몬스터에 맞서려면 있어야 할 레벨. */
  level: number;
  /** 권하는 환생 횟수. 바깥 사냥터에만 있다. */
  rebirths?: number;
  /** 땅에 곱하는 빛의 색. */
  tint?: string;
}

/** 갈림길의 팻말. `zone`은 가리키는 구역이다. */
export interface Sign {
  x: number;
  y: number;
  zone: number;
  arrow: string;
}

interface Spot {
  x: number;
  y: number;
}

/** 앞에 있는 구역이 이긴다. 번호는 0부터 차례대로다. */
export const ZONES = zoneData.zones as unknown as readonly Zone[];
export const SAFE_ZONES = ZONES.filter(({ safe }) => safe);
export const SIGNS: readonly Sign[] = zoneData.signs;

/** 처음 시작하고, 환생하면 돌아오는 마을. */
export const HOME_TOWN = ZONES[0]!;
export const TOWN_CENTER = centerOf(HOME_TOWN);

/** 구역의 한가운데. 안전지대에서는 이 둘레에서 깨어난다. */
export function centerOf({ rects }: Zone): Spot {
  const [left, top, right, bottom] = rects[0]!;
  return { x: (left + right + 1) / 2, y: (top + bottom + 1) / 2 };
}

export function zoneIndexAt(x: number, y: number): number {
  return ZONES.findIndex(({ rects }) =>
    rects.some(([left, top, right, bottom]) => x >= left && x <= right && y >= top && y <= bottom));
}

/** 맵 밖이면 undefined. */
export function zoneAt(x: number, y: number): Zone | undefined {
  return ZONES[zoneIndexAt(x, y)];
}

/** 안전지대 안인지. 상점과 대장간을 쓰고 환생할 수 있는 곳이다. */
export function isInTown(x: number, y: number): boolean {
  return zoneAt(x, y)?.safe ?? false;
}

/** 여기서 쓰러지면 깨어나는 안전지대. */
export function homeOf(x: number, y: number): Zone {
  const home = zoneAt(x, y)?.home;
  if (home !== undefined) return ZONES[home]!;
  const away = ({ rects }: Zone) => {
    const [left, top, right, bottom] = rects[0]!;
    return Math.max(left - x, 0, x - right) + Math.max(top - y, 0, y - bottom);
  };
  return SAFE_ZONES.reduce((best, zone) => (away(zone) < away(best) ? zone : best));
}

/** 이름 아래에 적는 글. "1~10레벨", "환생 2번부터" */
export function zoneDetail({ detail, rebirths }: Zone): string {
  return detail ?? `환생 ${rebirths}번부터`;
}

/** 팻말에 적는 글. "→ 동양 · 환생 2번부터", "← 초보자 마을" */
export function signText({ zone, arrow }: Sign): string {
  const to = ZONES[zone]!;
  return `${arrow} ${to.safe ? to.name : `${to.realm} · ${zoneDetail(to)}`}`;
}

/** 구역의 가장 약한 몬스터보다 이만큼 넘게 낮으면 몇 대 못 버틴다. */
const SAFE_GAP = 3;

/** 지금 들어가면 몇 대 못 버티는 곳인지. `rebirths`는 내가 환생한 횟수. */
export function isDangerous(zone: Zone, level: number, rebirths: number): boolean {
  return zone.rebirths === undefined ? level + SAFE_GAP < zone.level : rebirths < zone.rebirths;
}
