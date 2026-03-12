import type { OutlineColor, PlainColor } from '../game/aura';

/** RGBA가 차례로 든 그림. `ImageData`도 된다. */
interface Pixels {
  readonly data: Uint8ClampedArray;
  readonly width: number;
}

interface Box {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
}

/** 비치는 빛. 지팡이와 구슬의 둘레에만 있다. */
const GLOW = 1;
const BODY = 2;

/** 몸의 상하좌우에 닿은 칸만 하얗게 칠한 그림. 사방으로 한 칸씩 넓다. */
export function traceOutline({ data, width }: Pixels, { x, y, w, h }: Box): Uint8ClampedArray<ArrayBuffer> {
  const stride = w + 2;
  const cells = new Uint8Array(stride * (h + 2));
  for (let j = 0; j < h; j++) {
    for (let i = 0; i < w; i++) {
      const alpha = data[((y + j) * width + x + i) * 4 + 3]!;
      if (alpha > 0) cells[(j + 1) * stride + i + 1] = alpha === 0xff ? BODY : GLOW;
    }
  }
  fillTrappedGlow(cells, stride);
  const sides = [1, -1, stride, -stride];
  const line = new Uint8ClampedArray(cells.length * 4);
  cells.forEach((cell, at) => {
    if (cell === BODY || !sides.some((side) => cells[at + side] === BODY)) return;
    line.fill(0xff, at * 4, at * 4 + 4);
  });
  return line;
}

/**
 * 양옆이나 위아래가 몸으로 막힌 빛은 몸으로 친다. 구슬을 앞으로 내밀면 빛이 얼굴과 가슴을 덮는데,
 * 거기까지 선을 그으면 안 된다. 몸 밖으로 새어 나온 빛은 그대로 두어 선이 무기에 붙어 돌게 한다.
 */
function fillTrappedGlow(cells: Uint8Array, stride: number): void {
  const axes = [1, stride];
  const blocked = (from: number, step: number) => {
    let at = from + step;
    while (cells[at] === GLOW) at += step;
    return cells[at] === BODY;
  };
  for (let grown = true; grown; ) {
    grown = false;
    cells.forEach((cell, at) => {
      if (cell !== GLOW || !axes.some((step) => blocked(at, step) && blocked(at, -step))) return;
      cells[at] = BODY;
      grown = true;
    });
  }
}

const TINTS: Readonly<Record<PlainColor, number>> = {
  gray: 0xdde4f0,
  green: 0x59e06a,
  blue: 0x4db4ff,
  violet: 0xb56bff,
  orange: 0xff9a3c,
  red: 0xff4b4b,
  gold: 0xffd34d,
};

/** 무지개의 색. 오라의 그림과 같다. */
const RAINBOW = [0xff4b4b, 0xff9a3c, 0xffe14d, 0x59e06a, 0x4db4ff, 0x6f78ff, 0xc86bff];
/** 무지개 한 바퀴의 높이. 몸의 키와 같아 온 색이 한 번씩 보인다. */
const RAINBOW_PX = 24;
/** 색이 한 바퀴 흐르는 장면의 수. 무지개 오라의 장면 수와 같다. */
const RAINBOW_BEATS = 60;
const WHITENED = 0.15;

/** 발에서 `up`만큼 위의 테두리 색. 무지개만 높이와 장면에 따라 다르다. */
export function outlineTint(color: OutlineColor, up: number, beat: number): number {
  if (color !== 'rainbow') return TINTS[color];
  const cycle = RAINBOW_PX * RAINBOW_BEATS;
  const turn = (up * RAINBOW_BEATS - beat * RAINBOW_PX) % cycle;
  const at = (((turn + cycle) % cycle) * RAINBOW.length) / cycle;
  const i = Math.floor(at);
  return blend(blend(RAINBOW[i]!, RAINBOW[(i + 1) % RAINBOW.length]!, at - i), 0xffffff, WHITENED);
}

/** `from`에서 `to`로 `amount`(0~1)만큼 간 색. */
function blend(from: number, to: number, amount: number): number {
  const channel = (shift: number) => {
    const [a, b] = [(from >> shift) & 0xff, (to >> shift) & 0xff];
    return Math.round(a + (b - a) * amount) << shift;
  };
  return channel(16) | channel(8) | channel(0);
}
