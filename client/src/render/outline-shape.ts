import type { OutlineColor, PlainColor } from '../game/aura';
import { WHITE, blend } from './tint';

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

/** 무기 자리 그림에서 둘레의 선은 밝고 안쪽은 어둡다. */
const BRIGHT = 0xc0;

export interface Edge {
  /** 둘레의 선만 하얗게 칠한 그림. 크기는 원래 그림과 같다. */
  readonly line: Uint8ClampedArray<ArrayBuffer>;
  /** 그 선이 지나는 칸들. 그림의 왼쪽 위에서 잰다. */
  readonly spots: readonly (readonly [number, number])[];
  /** 무기가 보이는 칸이면 1. */
  readonly held: Uint8Array;
}

/** 무기 자리 그림을 선과 자리로 푼다. */
export function traceEdge({ data, width }: Pixels, { x, y, w, h }: Box): Edge {
  const line = new Uint8ClampedArray(w * h * 4);
  const held = new Uint8Array(w * h);
  const spots: [number, number][] = [];
  for (let j = 0; j < h; j++) {
    for (let i = 0; i < w; i++) {
      const from = ((y + j) * width + x + i) * 4;
      if (data[from + 3] === 0) continue;
      held[j * w + i] = 1;
      if (data[from]! < BRIGHT) continue;
      line.fill(0xff, (j * w + i) * 4, (j * w + i) * 4 + 4);
      spots.push([i, j]);
    }
  }
  return { line, spots, held };
}

/**
 * 무기에서 `reach`칸까지 번지는 하얀 빛. 사방으로 `reach`칸씩 넓다.
 * 무기가 있는 칸은 비워 무기가 흐려지지 않게 하고, 멀수록 옅다.
 */
export function spreadGlow(held: Uint8Array, w: number, h: number, reach: number): Uint8ClampedArray<ArrayBuffer> {
  const stride = w + reach * 2;
  const far = reach + 1;
  const away = new Uint8Array(stride * (h + reach * 2)).fill(far);
  held.forEach((cell, at) => {
    if (cell) away[(Math.floor(at / w) + reach) * stride + (at % w) + reach] = 0;
  });
  const sides = [1, -1, stride, -stride];
  for (let step = 1; step <= reach; step++) {
    // 옆줄로 넘어가 닿은 것처럼 보이는 칸은 그림의 왼쪽 끝과 오른쪽 끝이다. 거기까지는 무기에서 `reach`칸이 넘는다.
    const reached: number[] = [];
    away.forEach((cell, at) => {
      if (cell === far && sides.some((side) => away[at + side] === step - 1)) reached.push(at);
    });
    reached.forEach((at) => (away[at] = step));
  }
  const glow = new Uint8ClampedArray(away.length * 4);
  away.forEach((cell, at) => {
    if (cell === 0 || cell === far) return;
    glow.set([0xff, 0xff, 0xff, Math.round((0xff * (far - cell)) / far)], at * 4);
  });
  return glow;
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

/** 발에서 `up`만큼 위의 테두리 색. 무지개만 높이와 장면에 따라 다르다. 숫자로 주면 그 색이다. */
export function outlineTint(color: OutlineColor | number, up: number, beat: number): number {
  if (typeof color === 'number') return color;
  if (color !== 'rainbow') return TINTS[color];
  const cycle = RAINBOW_PX * RAINBOW_BEATS;
  const turn = (up * RAINBOW_BEATS - beat * RAINBOW_PX) % cycle;
  const at = (((turn + cycle) % cycle) * RAINBOW.length) / cycle;
  const i = Math.floor(at);
  return blend(blend(RAINBOW[i]!, RAINBOW[(i + 1) % RAINBOW.length]!, at - i), WHITE, WHITENED);
}
