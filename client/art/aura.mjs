import { Paint } from './lib/paint.mjs';

/** 환생 오라. 발밑에서 타오르는 불꽃을 식으로 그린다. 무기나 자세와 상관없이 몸 뒤에 하나만 깐다. */

const TAU = Math.PI * 2;
/** 불꽃은 열두 장면에 한 바퀴 돈다. 그래서 끝과 처음이 이어진다. */
const BEATS = 12;
/** 무지개의 색은 불꽃이 다섯 바퀴 도는 동안 한 바퀴 흐른다. */
const HUE_BEATS = BEATS * 5;
/** 무지개 한 바퀴의 높이. */
const HUE_PX = 58;
/** 검은 오라의 크기. 200번 환생부터 100번마다 하나씩 커진다. */
const BLACK_SIZES = [1, 1.25, 1.5, 1.75, 2, 2.25, 2.5, 2.75, 3];

const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const WHITE = [255, 255, 255];
const GOLD = rgb('#ffd34d');

const RAINBOW = ['#ff4b4b', '#ff9a3c', '#ffe14d', '#59e06a', '#4db4ff', '#6f78ff', '#c86bff'].map(rgb);
function hue(turn) {
  const at = (((turn % 1) + 1) % 1) * RAINBOW.length;
  const i = Math.floor(at);
  return mix(RAINBOW[i], RAINBOW[(i + 1) % RAINBOW.length], at - i);
}

/** 한 색 오라. 가장자리의 진한 색, 몸통, 안쪽 띠의 밝은 빛. */
const COLORS = {
  gray: ['#7f8cab', '#b4c0d8', '#ffffff'],
  green: ['#27b850', '#59e06a', '#d9ffd2'],
  blue: ['#2b86ee', '#4db4ff', '#d6f3ff'],
  violet: ['#8f3df0', '#b56bff', '#f0dcff'],
  orange: ['#f0701a', '#ff9a3c', '#ffe3b8'],
  red: ['#dc1f35', '#ff4b4b', '#ffd0c4'],
  gold: ['#f08c00', '#ffc21c', '#fff6b4'],
};

/** 씨앗이 같으면 같은 수열. 갈래와 불티의 자리는 이 순서로 정해진다. */
function sequence(seed, factor) {
  let state = seed;
  return () => (state = (state * factor) % 2147483647) / 2147483647;
}

/** 불꽃의 갈래들. 커지면 도트를 늘리지 않고 갈래를 더한다. */
function tonguesOf(size) {
  const next = sequence(7, 16807);
  const count = Math.round(11 + (size - 1) * 6);
  const [width, height] = [13 * size, 62 * size ** 0.74];
  const big = size > 1;
  return Array.from({ length: count }, (_, i) => {
    const u = (i / (count - 1)) * 2 - 1;
    const aside = Math.abs(u);
    return {
      x: u * width,
      length: height * (1 - (big ? 0.62 : 0.5) * aside ** 1.5) * (i % 2 ? 1 : 0.74) * (0.92 + 0.16 * next()),
      radius: (5 + 2.6 * (1 - aside)) * (0.75 + size * 0.42),
      lean: u * (big ? 5.5 : 7) * size,
      phase: next(),
      base: (0.4 + (1 - aside ** 2) * 1.5) * size - (big ? 0 : aside * 2),
    };
  });
}

/** 발에서 `up`만큼 위의 한 줄에서 갈래마다의 가운데와 반너비. 물결이 위로 올라가며 끝으로 갈수록 크게 휜다. */
function sliceAt(tongues, up, t, size) {
  const slice = [];
  for (const { x, length, radius, lean, phase, base } of tongues) {
    const s = (up + base) / (length * (0.86 + 0.14 * Math.sin(TAU * (t + phase))));
    if (s < -0.1 || s > 1) continue;
    const tip = Math.max(0, s);
    const sway = Math.sin(TAU * (tip * 1.35 - t + phase)) * (0.5 + 2.6 * tip) * (0.7 + size * 0.3);
    const round = s < 0 ? Math.sqrt(Math.max(0, 1 - (s / 0.1) ** 2)) : 1;
    slice.push({
      middle: x + lean * Math.sin(tip * Math.PI * 0.62) + sway - x * tip * tip * 0.55,
      half: radius * (1 - tip) ** 0.72 * (1 + 0.18 * Math.sin(TAU * (tip * 2 - t + phase * 3))) * round,
      tip,
    });
  }
  return slice;
}

/** 불꽃의 가장자리에서 안으로 들어온 거리. 밖이면 음수. `tip`은 그 갈래의 끝에 얼마나 가까운지(0~1). */
function depthAt(slice, dx) {
  let best = { depth: -9, tip: 0 };
  for (const { middle, half, tip } of slice) {
    const depth = half - Math.abs(dx - middle);
    if (depth > best.depth) best = { depth, tip };
  }
  return best;
}

const HALO = 1.6;

/** 가장자리부터 진한 테, 밝은 띠, 몸통, 비치는 속. 어느 색이든 이 순서다. `core`는 속의 불투명도. */
function flameColor(depth, [edge, body, light], core) {
  if (depth <= 0) return [body, 0.16];
  if (depth < 1.05) return [edge, 1];
  if (depth < 2.4) return [light, 0.96];
  if (depth < 4.2) return [mix(body, light, 0.2), 0.88];
  return [mix(body, light, 0.4), core];
}

/** 무지개는 띠마다 같은 색에 흰빛만 섞는다. */
function rainbowColor(depth, up, turn) {
  const color = hue(up / HUE_PX - turn);
  if (depth <= 0) return [color, 0.16];
  if (depth < 1.05) return [mix(color, WHITE, 0.05), 1];
  if (depth < 2.4) return [mix(color, WHITE, 0.55), 0.96];
  if (depth < 4.2) return [mix(color, WHITE, 0.2), 0.88];
  return [mix(color, WHITE, 0.4), 0.74];
}

const [SILVER, VIOLET, HAZE] = ['#e4d8ff', '#8f5cff', '#8d6bff'].map(rgb);
const [DUSK, NIGHT, VOID, VEIN, SMOKE] = ['#5a35b8', '#261546', '#07050d', '#4a2c8f', '#1e1238'].map(rgb);

/** 속은 검고 가장자리만 빛난다. 큰 것은 몸에서 멀수록 옅어진다. 속에서도 보랏빛 불길(`inner`)이 희미하게 타오른다. */
function blackColor(depth, up, size, inner) {
  if (depth <= 0) return [HAZE, 0.2];
  const far = Math.min(1, up / (40 * size));
  const fade = size > 1 ? 1 - 0.28 * far : 1;
  if (depth < 1.05) return [mix(SILVER, VIOLET, far), 0.95 * fade];
  if (depth < 2.3) return [DUSK, 0.94 * fade];
  if (depth < 4) return [NIGHT, 0.94 * fade];
  const { depth: vein, tip } = inner();
  const color = tip > 0.3 && vein > 0 && vein < 1.1 ? VEIN : tip > 0.24 && vein > 0 && vein < 2.8 ? SMOKE : VOID;
  return [color, 0.93 * fade];
}

function drawFlame(paint, t, size, colorAt) {
  const tongues = tonguesOf(size);
  const inner = tonguesOf(size * 0.62);
  const side = Math.ceil(24 * size + 6);
  for (let up = -Math.ceil(9 * size); up <= Math.ceil(62 * size); up++) {
    const slice = sliceAt(tongues, up, t, size);
    const innerSlice = sliceAt(inner, up - 1, (t + 0.4) % 1, size * 0.62);
    for (let dx = -side; dx <= side; dx++) {
      const { depth } = depthAt(slice, dx);
      if (depth > -HALO) paint.mix(dx, -up, ...colorAt(depth, up, () => depthAt(innerSlice, dx)));
    }
  }
}

/** 한 바퀴에 세 줄, 많아야 1초에 세 번이 안 되게 친다. 보스의 경고나 필살기로 보이지 않게 가늘고 곧 사라진다. */
const BOLTS = 3;
const [SPARK, GLOW] = ['#f4eeff', '#a47bff'].map(rgb);

function drawBolts(paint, t, size) {
  const next = sequence(31, 16807);
  for (let i = 0; i < BOLTS; i++) {
    const age = (t - i / BOLTS + 1) % 1;
    const side = i % 2 ? 1 : -1;
    let x = side * (9 + 9 * next()) * size;
    let up = (4 + 10 * next()) * size;
    const turns = Array.from({ length: 9 + Math.floor(next() * 5) }, () => [next(), next()]);
    // 작은 불꽃에서는 짧게 쳐서 밖으로 뻗지 않게 한다.
    turns.length = Math.round(turns.length * (0.25 + size * 0.25));
    if (age > 0.26) continue;
    const alpha = 1 - age / 0.3;
    for (const [aside, rise] of turns) {
      const [toX, toUp] = [x + (aside * 2 - 1) * 6 - side * 1.4, up + 2 + rise * 4];
      const steps = Math.max(Math.abs(toX - x), toUp - up);
      for (let k = 0; k <= steps; k++) {
        const [px, py] = [Math.round(x + ((toX - x) * k) / steps), Math.round(-up - ((toUp - up) * k) / steps)];
        paint.mix(px, py, SPARK, alpha);
        paint.mix(px + 1, py, GLOW, alpha * 0.6);
      }
      [x, up] = [toX, toUp];
    }
  }
}

/** 위로 흩어지는 불티. */
function drawEmbers(paint, t, size, count, colorAt) {
  const next = sequence(99, 48271);
  for (let i = 0; i < count; i++) {
    const phase = next();
    const side = next() * 2 - 1;
    const wobble = next();
    const p = (t + phase) % 1;
    const up = Math.round((4 + p * 48) * size);
    const x = Math.round(side * (17 - 6 * p) * size + Math.sin(TAU * (p * 1.5 + wobble)) * 2.2);
    const alpha = p < 0.15 ? p / 0.15 : 1 - Math.max(0, p - 0.55) / 0.45;
    const color = colorAt(up, i);
    paint.mix(x, -up, color, alpha);
    if (wobble > 0.45) paint.mix(x, -up - 1, color, alpha * 0.7);
    if (wobble > 0.75) paint.mix(x + 1, -up, color, alpha * 0.7);
  }
}

/** 금빛 오라에만 돋는 십자 별. 저마다 한 바퀴에 한 번 커졌다 작아진다. 발 가운데에서 오른쪽, 위로 떨어진 거리. */
const STARS = [[-17, 33], [15, 41], [-21, 12], [20, 21], [-9, 51], [8, 57]];

function drawStars(paint, t, color) {
  STARS.forEach(([x, up], i) => {
    const age = (t - i / STARS.length + 1) % 1;
    const reach = age < 0.45 ? [1, 2, 2, 1, 1, 0][Math.floor(age * BEATS)] : -1;
    if (reach < 0) return;
    for (let k = 1; k <= reach; k++) {
      const alpha = k === 1 ? 0.95 : 0.6;
      for (const [dx, dy] of [[k, 0], [-k, 0], [0, k], [0, -k]]) paint.mix(x + dx, -up + dy, color, alpha);
    }
    paint.mix(x, -up, WHITE, 1);
  });
}

const EMBERS = 14;

/** 일곱 색의 마지막인 금색은 속이 짙고 불티가 많고 별이 돋는다. */
function plainFrame(name, t) {
  const tones = COLORS[name].map(rgb);
  const spark = mix(tones[1], tones[2], 0.5);
  const isLast = name === 'gold';
  const paint = new Paint();
  drawFlame(paint, t, 1, (depth) => flameColor(depth, tones, isLast ? 0.9 : 0.74));
  drawEmbers(paint, t, 1, isLast ? EMBERS * 2 : EMBERS, () => spark);
  if (isLast) drawStars(paint, t, tones[2]);
  return paint;
}

function rainbowFrame(beat) {
  const [t, turn] = [(beat % BEATS) / BEATS, beat / HUE_BEATS];
  const paint = new Paint();
  drawFlame(paint, t, 1, (depth, up) => rainbowColor(depth, up, turn));
  drawEmbers(paint, t, 1, EMBERS, (up) => mix(hue(up / HUE_PX - turn), WHITE, 0.45));
  return paint;
}

function blackFrame(size, t) {
  const paint = new Paint();
  drawFlame(paint, t, size, (depth, up, inner) => blackColor(depth, up, size, inner));
  drawBolts(paint, t, size);
  drawEmbers(paint, t, size, EMBERS + (size - 1) * 8, (_, i) => (i % 3 ? rgb('#c9b2ff') : GOLD));
  return paint;
}

const beats = (count, draw) => Array.from({ length: count }, (_, beat) => draw(beat));

/** 이름 → 차례로 넘길 장면들. 이름은 브라우저 코드와의 약속이다. */
export function drawAuras() {
  return new Map([
    ...Object.keys(COLORS).map((name) => [name, beats(BEATS, (beat) => plainFrame(name, beat / BEATS))]),
    ['rainbow', beats(HUE_BEATS, rainbowFrame)],
    ...BLACK_SIZES.map((size) => [`black_${size * 100}`, beats(BEATS, (beat) => blackFrame(size, beat / BEATS))]),
  ]);
}
