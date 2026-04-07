import { SHOP } from './data';

/** 강화한 장비가 내는 빛. 무기는 든 사람의 손에서, 모든 장비는 가방의 칸에서 보인다. */

/** +1부터 한 번 강화할 때마다 바뀌는 테두리의 색. 마지막 색에 닿으면 그 뒤로는 그대로다. */
export const EDGE_COLORS = [
  'gray', 'green', 'teal', 'blue', 'violet', 'pink', 'orange', 'red', 'gold', 'rainbow',
] as const;

export type EdgeColor = (typeof EDGE_COLORS)[number];

const HALO_COLORS = [
  'gray', 'green', 'blue', 'violet', 'orange', 'red', 'gold', 'rainbow', 'black', 'black',
] as const;

export type HaloColor = (typeof HALO_COLORS)[number];

/** 단계마다 빛이 장비 밖으로 번지는 거리. 검은 오라에서 더 넓어진다. */
const HALO_REACH = [3, 3, 3, 3, 4, 4, 4, 4, 5, 6] as const;

const HALO_EVERY = 100;

/** 오라가 생기거나 한 단계 오르는 강화 수치. +100부터 백마다, 그리고 강화의 끝. */
export const HALO_STEPS: readonly number[] = [
  ...Array.from({ length: HALO_COLORS.length - 1 }, (_, i) => (i + 1) * HALO_EVERY),
  SHOP.enhance.max,
];

export interface Halo {
  /** 1부터. 클수록 나중에 얻는다. */
  readonly step: number;
  readonly color: HaloColor;
  /** 빛이 장비 밖으로 번지는 거리(그림 픽셀). */
  readonly reach: number;
  /** 한꺼번에 떠오르는 불티의 수. */
  readonly sparks: number;
}

export interface GearGlow {
  readonly edge: EdgeColor;
  /** 테두리만 있으면 null. */
  readonly halo: Halo | null;
}

/** 강화 수치로 정해지는 빛. 강화하지 않았으면 null. */
export function glowOf(plus: number): GearGlow | null {
  if (plus < 1) return null;
  const edge = EDGE_COLORS[Math.min(plus, EDGE_COLORS.length) - 1]!;
  const step = HALO_STEPS.filter((from) => plus >= from).length;
  if (step === 0) return { edge, halo: null };
  return { edge, halo: { step, color: HALO_COLORS[step - 1]!, reach: HALO_REACH[step - 1]!, sparks: step + 1 } };
}

/** `plus`에서 더 강화하면 겉모습이 언제 어떻게 달라지는지 한 줄로. 더 달라질 것이 없으면 null. */
export function nextGlowText(plus: number): string | null {
  if (plus < EDGE_COLORS.length) return '성공하면 테두리의 색이 바뀝니다.';
  const next = HALO_STEPS.find((from) => from > plus);
  if (next === undefined) return null;
  return `+${next}에 ${next === HALO_STEPS[0] ? '오라가 생깁니다' : '오라가 한 단계 오릅니다'}.`;
}

/** 한 가지 색으로 빛나는 것들의 색. 무지개와 검정은 그리는 쪽이 따로 다룬다. */
export const GLOW_TINTS: Readonly<Record<Exclude<EdgeColor, 'rainbow'>, number>> = {
  gray: 0xdde4f0,
  green: 0x59e06a,
  teal: 0x3fd8c4,
  blue: 0x4db4ff,
  violet: 0xb56bff,
  pink: 0xff7ad1,
  orange: 0xff9a3c,
  red: 0xff4b4b,
  gold: 0xffd34d,
};

/** 검은 오라가 둘레를 덮는 색. */
export const GLOW_BLACK = 0x0d0718;

/** 가방의 칸처럼 그림 밖에서 쓰는 색 이름. 무지개는 null. */
export function glowCss(color: EdgeColor | HaloColor): string | null {
  if (color === 'rainbow') return null;
  const tint = color === 'black' ? GLOW_BLACK : GLOW_TINTS[color];
  return `#${tint.toString(16).padStart(6, '0')}`;
}
