/** 환생을 거듭하면 몸에 두르는 테두리와 오라. 다섯 번마다 이 순서로 색이 바뀐다. */
export const AURA_COLORS = ['gray', 'green', 'blue', 'violet', 'orange', 'red', 'gold'] as const;

export type PlainColor = (typeof AURA_COLORS)[number];
export type OutlineColor = PlainColor | 'rainbow';
export type FlameColor = OutlineColor | 'black';

export interface Aura {
  /** 1~16. 클수록 나중에 얻는다. */
  readonly step: number;
  readonly outline: OutlineColor;
  /** 테두리만 있으면 null. */
  readonly flame: FlameColor | null;
  /** 검은 오라만 1보다 커진다. */
  readonly size: number;
}

const EVERY = 5;
const RAINBOW_FROM = 100;
const BLACK_FROM = 200;
/** 검은 오라가 한 번 커지는 데 드는 환생과, 커지는 횟수의 끝. 한 사람이 화면을 덮지 않게 멈춘다. */
const GROWS_EVERY = 100;
const MOST_GROWN = 8;

/** 환생한 횟수로 정해지는 오라. 다섯 번이 안 되면 null. */
export function auraOf(rebirths: number): Aura | null {
  if (rebirths >= BLACK_FROM) {
    const grown = Math.min(MOST_GROWN, Math.floor((rebirths - BLACK_FROM) / GROWS_EVERY));
    return { step: 16, outline: 'gold', flame: 'black', size: 1 + grown / 4 };
  }
  if (rebirths >= RAINBOW_FROM) return { step: 15, outline: 'rainbow', flame: 'rainbow', size: 1 };
  const colors = AURA_COLORS.length;
  const step = Math.min(colors * 2, Math.floor(rebirths / EVERY));
  if (step === 0) return null;
  // 불꽃이 회색부터 다시 시작해도 약해 보이지 않게 금색 테두리는 지킨다.
  if (step > colors) return { step, outline: 'gold', flame: AURA_COLORS[step - colors - 1]!, size: 1 };
  return { step, outline: AURA_COLORS[step - 1]!, flame: null, size: 1 };
}
