import { Canvas, sprite } from '../lib/canvas.mjs';
import { random } from '../lib/random.mjs';
import { lambert, tone } from '../lib/shading.mjs';
import { DEBRIS, DUST, TAU, at, eachPixel, frames, puffs, ring } from './fx.mjs';
import { FALLING_ARROW, STUCK_ARROW, oval } from './skill-fx.mjs';

// 화면 전체를 덮는 필살기도 원래 크기로 그린다. 한 장으로 덮지 않고, 옮기거나 이어 붙여 채운다.

const noise = (seed, count) => {
  const rng = random(seed);
  return Array.from({ length: count }, () => rng.next());
};
const wrap = (value, size) => ((value % size) + size) % size;

/** 검기 뒤로 찢기는 불꽃 혀. 줄마다의 길이이고, 폭이 제각각인 혀가 끝으로 갈수록 뾰족하다. */
const LICKS = (() => {
  const rng = random(72);
  const rows = [];
  while (rows.length < 160) {
    const width = rng.int(5, 19);
    const lean = 0.25 + rng.next() * 0.5;
    for (let i = 0; i < width; i++) {
      const t = (i + 0.5) / width;
      rows.push((width / 19) * (t < lean ? t / lean : (1 - t) / (1 - lean)) ** 1.5 * 1.3);
    }
  }
  return rows;
})();
/** 언월도: 오른쪽으로 날아가는 집채만 한 초승달 검기. 뒤로 불길이 찢긴다. */
const crescent = [
  { half: 50, bulge: 24, belly: 13, tail: 6 },
  { half: 79, bulge: 36, belly: 22, tail: 18 },
  { half: 79, bulge: 36, belly: 18, tail: 22, dryness: 0.22 },
  { half: 76, bulge: 34, belly: 10, tail: 24, dryness: 0.62 },
].map(({ half, bulge, belly, tail, dryness = 0 }) => {
  const canvas = new Canvas(60, 160);
  const bristles = noise(71, 160);
  const curve = (depth, dy) => {
    const radius = (half * half + depth * depth) / (2 * depth);
    return radius - Math.sqrt(Math.max(0, radius * radius - dy * dy));
  };
  return eachPixel(canvas, (x, y) => {
    const dy = y - 79.5;
    if (Math.abs(dy) > half) return;
    const front = 58 - curve(bulge, dy);
    const back = 58 - belly - curve(bulge - belly, dy);
    const t = (front - x) / Math.max(1, front - back);
    if (t < 0) return;
    if (t <= 1) {
      if (bristles[y] < dryness * (0.35 + t)) return;
      canvas.set(x, y, t < 0.18 ? 'paper3' : t < 0.42 ? 'gold3' : t < 0.64 ? 'gold2' : t < 0.84 ? 'red3' : 'red2');
      return;
    }
    const lick = LICKS[y] * tail * (1 - (Math.abs(dy) / half) ** 2);
    if (back - x < lick && bristles[y] >= dryness) canvas.set(x, y, back - x < lick * 0.55 ? 'red2' : 'red1');
  });
});

/** 카타나: 화면 끝에서 끝까지 이어 놓는 한 줄. 지나간 자리가 갈라졌다가 닫힌다. */
const cutRow = (step, x, y) => {
  const side = y - 11.5;
  const off = Math.abs(side);
  if (step === 0) return off < 1 ? 'paper3' : null;
  if (step === 1) return off < 2 ? 'paper3' : off < 3 ? 'blue5' : off < 5 ? 'blue3' : off < 6 ? 'blue1' : null;
  // 48픽셀마다 되풀이되는 물결만 섞어 이음새가 맞는다.
  const wave = (x / 48) * TAU + (side > 0 ? 2 : 0);
  const ripple = Math.sin(wave) * 0.6 + Math.sin(wave * 3 + 1) * 0.7;
  if (step === 2) {
    const gap = 2.6 + ripple;
    return off < gap ? 'blue0' : off < gap + 1.4 ? 'paper3' : off < gap + 2.6 ? 'blue4' : off < gap + 3.6 && wrap(x + y * 7, 16) < 11 ? 'blue2' : null;
  }
  return off > 2.4 && off < 4 && wrap(x + (side > 0 ? 9 : 0), 24) < 13 ? (off < 3 ? 'blue5' : 'blue3') : null;
};
const SPLINTERS = [[5, 4], [17, 19], [29, 3], [38, 20], [44, 6], [11, 21]];
const cutOf = (tapers) =>
  frames(4, (step) => {
    const canvas = new Canvas(48, 24);
    eachPixel(canvas, (x, y) => {
      if (tapers && Math.abs(y - 11.5) > 7 * (1 - (x / 47) ** 1.7)) return;
      const color = cutRow(step, x, y);
      if (color) canvas.set(x, y, color);
    });
    if (step > 1) {
      for (const [x, y] of SPLINTERS) {
        if (tapers && x > 24) continue;
        const drift = (step - 1) * (y < 12 ? -1 : 1);
        canvas.set(x, y + drift, 'paper3').set(x + 1, y + drift, 'blue4');
      }
    }
    return canvas;
  });

/** 조선쌍칼: 화면 여기저기를 긋는 붉은 칼자국 하나. */
const rend = [
  { from: 0, to: 0.62, thick: 4 },
  { from: 0, to: 1, thick: 11 },
  { from: 0.12, to: 1, thick: 9.5, dryness: 0.28 },
  { from: 0.42, to: 1, thick: 7, dryness: 0.6 },
].map(({ from, to, thick, dryness = 0 }) => {
  const canvas = new Canvas(128, 28);
  const bristles = noise(81, 16);
  return eachPixel(canvas, (x, y) => {
    const t = x / 127;
    if (t < from || t > to) return;
    const along = (t - from) / (to - from);
    const width = thick * Math.min(1, along * 1.7) ** 0.9 * Math.min(1, (1 - along) * 4.5) ** 0.8;
    // 날 끝이 지난 안쪽 선은 한 줄로 매끈하고, 두께는 바깥으로만 붙는다.
    const depth = 25 - 48 * t * (1 - t) - y;
    if (depth < 0 || depth > width || bristles[Math.floor(depth * 1.5)] < dryness * (1.25 - along)) return;
    const edge = depth / width;
    canvas.set(x, y, edge < 0.22 ? 'red2' : edge < 0.44 ? 'red3' : edge < 0.78 ? 'paper3' : 'gold3');
  });
});

/** 큰 방패: 바닥이 갈라진 금 한 토막. 양 끝이 가운데에서 만나 길게 이어진다. */
const CRACK = [0, 6, -2, 5, -6, 3, 0];
const BRANCHES = [[11, 6, 16, 19], [21, -2, 15, -17], [32, 5, 41, 18], [43, -6, 49, -19]];
const fractureOf = (tapers) =>
  frames(4, (step) => {
    const canvas = new Canvas(64, 48);
    const middle = 23.5;
    const chips = noise(91, 32);
    const spine = (x) => {
      const along = (x / 64) * 6;
      const i = Math.min(5, Math.floor(along));
      return middle + CRACK[i] + (CRACK[i + 1] - CRACK[i]) * (along - i);
    };
    const taper = (x) => (tapers ? Math.max(0, 1 - (x / 56) ** 1.5) : 1);
    const spread = [1.4, 5.5, 6, 5][step];
    for (const [x0, y0, x1, y1] of BRANCHES) {
      if (step === 0 || (tapers && x0 > 24)) continue;
      canvas.line(x0, middle + y0, x1, middle + y1, step === 3 ? 'ink2' : 'ink').line(x0 + 1, middle + y0, x0 + (x1 - x0) * 0.6, middle + y1 * 0.7, 'ink');
    }
    for (let x = 0; x < 64; x++) {
      const half = spread * taper(x) * (0.65 + chips[(x >> 1) % 32] * 0.55);
      if (half < 0.4) continue;
      const center = spine(x);
      for (let y = Math.floor(center - half - 1); y <= center + half + 1; y++) {
        const off = Math.abs(y - center) / half;
        // 아래쪽 벼랑 끝만 빛을 받아 파인 깊이가 보인다.
        if (off > 1) {
          if (y > center && step > 0) canvas.set(x, y, step === 3 ? 'stone1' : 'stone3');
          continue;
        }
        const glow = [null, off < 0.3 ? 'gold3' : off < 0.52 ? 'gold2' : off < 0.74 ? 'red2' : null, off < 0.28 ? 'red3' : off < 0.55 ? 'red1' : null, off < 0.3 ? 'red0' : null][step];
        canvas.set(x, y, glow ?? (step === 3 ? 'ink2' : 'ink'));
      }
    }
    if (step === 1 || step === 2) {
      const lift = step === 1 ? 0 : 3;
      for (const [x, y, kind] of [[6, 10, 0], [25, 34, 1], [36, 8, 1], [50, 33, 0], [16, 38, 1]]) {
        if (!tapers || x < 40) canvas.blit(DEBRIS[kind], x, y + (y < 24 ? -lift : lift) - 2);
      }
      const clouds = [[12, 13, 3], [30, 35, 3.4], [44, 12, 2.6], [54, 36, 2.8]].filter(([x]) => !tapers || x < 44);
      if (step === 2) puffs(canvas, clouds, DUST);
    }
    return canvas;
  });

// 넋으로 이루어진 말과 장수. 풀밭에서도 뜨게 몸은 희고 그늘만 옥빛이다.
const SPIRIT = ['jade1', 'jade2', 'jade3', 'blue5', 'paper3'];
const SHADE = ['jade1', 'jade1', 'jade2', 'jade3'];
/** 두 점을 잇는 둥근 막대. 왼쪽 위에서 빛을 받는다. */
function limb(canvas, [x0, y0, r0], [x1, y1, r1], ramp) {
  const [dx, dy] = [x1 - x0, y1 - y0];
  const length = dx * dx + dy * dy || 1;
  return eachPixel(canvas, (x, y) => {
    const t = Math.max(0, Math.min(1, ((x - x0) * dx + (y - y0) * dy) / length));
    const radius = r0 + (r1 - r0) * t;
    const [nx, ny] = [(x - x0 - dx * t) / radius, (y - y0 - dy * t) / radius];
    if (nx * nx + ny * ny <= 1) canvas.set(x, y, tone(ramp, 0.55 + lambert(nx, ny) * 0.5));
  });
}
const path = (canvas, points, ramp) => {
  for (let i = 1; i < points.length; i++) limb(canvas, points[i - 1], points[i], ramp);
  return canvas;
};
const GALLOP = [
  { rise: -2, front: [[46, 40], [54, 45]], frontFar: [[48, 37], [57, 40]], back: [[11, 41], [4, 46]], backFar: [[14, 42], [8, 49]] },
  { rise: 0, front: [[43, 42], [45, 52]], frontFar: [[46, 40], [52, 47]], back: [[12, 41], [9, 49]], backFar: [[18, 43], [12, 48]] },
  { rise: 1, front: [[37, 43], [31, 47]], frontFar: [[41, 43], [36, 49]], back: [[24, 42], [27, 50]], backFar: [[27, 41], [32, 48]] },
  { rise: -1, front: [[45, 38], [44, 46]], frontFar: [[43, 42], [38, 47]], back: [[20, 44], [16, 52]], backFar: [[24, 44], [22, 52]] },
];
/** 칼과 방패: 오른쪽으로 내달리는 기마병의 넋. 네 장을 되풀이한다. */
const cavalry = GALLOP.map(({ rise, front, frontFar, back, backFar }, step) => {
  const body = new Canvas(64, 56);
  const leg = (hip, [knee, hoof], ramp) => path(body, [[...hip, 3.4], [...knee, 2.1], [...hoof, 1.5]], ramp);
  const y = rise;
  leg([38, 34 + y], frontFar, SHADE);
  leg([20, 34 + y], backFar, SHADE);
  path(body, [[14, 27 + y, 2.6], [7, 25 + y + (step % 2), 2.6], [1, 28 + y - (step % 2) * 2, 1.4]], SPIRIT);
  path(body, [[20, 30 + y, 7.4], [30, 31 + y, 6.4], [38, 30 + y, 7]], SPIRIT);
  path(body, [[40, 27 + y, 5.4], [48, 17 + y, 3.6]], SPIRIT);
  path(body, [[48, 16 + y, 3.6], [56, 21 + y, 2.2]], SPIRIT);
  body.line(47, 13 + y, 48, 9 + y, 'paper3').line(48, 13 + y, 49, 10 + y, 'jade3');
  leg([37, 34 + y], front, SPIRIT);
  leg([19, 33 + y], back, SPIRIT);
  body.outline('leaf0');
  // 갈기와 고삐, 눈.
  for (let i = 0; i < 6; i++) body.line(46 - i * 1.5, 12 + y + i * 2.4, 40 - i * 1.4, 13 + y + i * 2.4 + (step % 2), i % 2 ? 'gold1' : 'gold2');
  body.line(53, 20 + y, 36, 24 + y, 'red1').set(51, 16 + y, 'ink');
  body.line(24, 25 + y, 36, 25 + y, 'gold2').line(24, 26 + y, 35, 26 + y, 'red2').line(25, 27 + y, 34, 27 + y, 'red1');

  const rider = new Canvas(64, 56);
  path(rider, [[25, 13 + y, 3], [17, 14 + y + (step % 2), 3.4], [9, 17 + y - (step % 2), 2]], ['red0', 'red1', 'red2', 'red3']);
  path(rider, [[29, 24 + y, 4.4], [30, 14 + y, 4.2]], SPIRIT);
  path(rider, [[30, 25 + y, 2.6], [36, 31 + y, 2.2], [35, 36 + y, 1.6]], SPIRIT);
  path(rider, [[32, 7 + y, 3.6], [32, 6 + y, 3.4]], SPIRIT);
  rider.line(28, 5 + y, 35, 5 + y, 'gold2').line(31, 0, 31, 3 + y, 'gold2').rect(33, 7 + y, 3, 1, 'ink');
  rider.outline('leaf0');
  rider.line(12, 23 + y, 58, 14 + y, 'wood0').line(12, 22 + y, 58, 13 + y, 'wood4');
  rider.map(['xx...', '.xxx.', 'mxxxx', '.mmm.', 'mm...'], { x: 'paper3', m: 'blue3' }, 57, 10 + y);
  rider.map(['ggggg', 'rrrr.', 'rrr..', 'rr...'], { g: 'gold2', r: 'red2' }, 49, 17 + y);
  puffs(rider, [[27, 19 + y, 5.4]], [[1.12, 'ink'], [0.95, 'wood4'], [0.76, 'red2', 0.2], [0.34, 'gold2', 0.4], [0.16, 'gold3', 0.6]]);
  return body.blit(rider);
});

/** 지팡이: 하늘에서 내리꽂는 벼락 기둥. bolt가 굵기, veins가 곁을 타는 번개의 색이다. */
const PILLAR = [
  { bolt: 1.4, veins: ['plum3'] },
  { bolt: 10, veins: ['plum3', 'gold3'] },
  { bolt: 8, veins: ['gold3', 'plum3'] },
  { bolt: 3.4, veins: ['plum3', 'plum2'] },
  { bolt: 0, veins: [] },
];
/** 기둥 곁을 타는 번개의 꺾인 곳. [내려온 높이, 기둥에서 벗어난 거리]. */
const VEINS = [
  [[0, 1], [7, 6], [12, 3], [24, 9], [29, 5], [34, -2], [45, -8], [50, -4], [58, -7], [64, 1]],
  [[0, -2], [10, -7], [16, -3], [21, 4], [33, 8], [38, 3], [47, 7], [53, -3], [60, -8], [64, -2]],
];
function column(canvas, step, { rows, seed, flare = () => 1 }) {
  const { bolt, veins } = PILLAR[step];
  const middle = canvas.width / 2 - 0.5;
  const jitter = noise(seed + step, 32);
  for (let y = 0; y < rows; y++) {
    const half = bolt * flare(y) * (0.82 + jitter[(y >> 1) % 32] * 0.36);
    for (let x = 0; x < canvas.width; x++) {
      const off = Math.abs(x - middle) / half;
      if (off <= 1) canvas.set(x, y, off < 0.36 ? 'paper3' : off < 0.62 ? 'gold3' : off < 0.8 ? 'plum3' : 'plum2');
    }
  }
  // 64픽셀마다 되풀이되는 꺾임이라 기둥을 이어 놓아도 끊기지 않는다.
  veins.forEach((color, i) => {
    const bends = VEINS[(i + step) % VEINS.length];
    const spot = ([y, bend]) => [middle + Math.sign(bend) * bolt * 0.7 + bend, y];
    const run = (from, to) => {
      canvas.line(...from, ...to, color);
      if (step < 3) canvas.line(from[0] + 1, from[1], to[0] + 1, to[1], color);
    };
    for (let top = 0; top < rows; top += 64) {
      for (let k = 1; k < bends.length; k++) {
        const [from, to] = [bends[k - 1], bends[k]].map(([y, bend]) => spot([y + top, bend]));
        if (from[1] < rows) run(from, to);
        // 꺾이는 곳 몇에서만 잔가지가 바깥으로 뻗는다.
        if (k % 3 === 1 && to[1] < rows - 8) canvas.line(...to, to[0] + Math.sign(bends[k][1]) * 5, to[1] + 6, color);
      }
    }
  });
  return canvas;
}
/** 마지막 장은 비어 있다. 밑동과 장을 맞추려고 두되 자리는 차지하지 않는다. */
const pillarTop = frames(5, (step) => (step === 4 ? new Canvas(2, 2) : column(new Canvas(48, 64), step, { rows: 64, seed: 101 })));
/** 기둥의 밑동. 맞는 곳의 가운데에서 꼭 네 칸 위까지 그려, 그 위에 pillar_top을 네 칸마다 얹으면 이어진다. */
const FLOOR = 64;
const pillar = frames(5, (step) => {
  const canvas = new Canvas(64, FLOOR + 10);
  const rim = (spread, outer, inner, broken) => oval(canvas, FLOOR, spread, outer, inner, broken);
  if (step === 2) rim(26, 'plum2', 'gold3', false);
  if (step === 3) rim(28.5, 'plum1', 'plum3', false);
  if (step === 4) rim(29, 'plum1', 'plum2', true);
  column(canvas, step, { rows: FLOOR, seed: 111, flare: (y) => 1 + Math.max(0, (y - 48) / 16) ** 2 * 0.8 });
  const splash = [
    [[0, -1, 3]],
    [[0, -2, 11], [-11.5, 1, 6], [11.5, 1, 6], [-18.5, 3, 3], [18.5, 3, 3]],
    [[0, -1, 9], [-9.5, 1, 4], [9.5, 1, 4]],
    [[0, 0, 4]],
    [],
  ][step];
  puffs(canvas, at(31.5, FLOOR, splash), [[1.1, 'plum2'], [0.92, 'plum3'], [0.72, 'gold2'], [0.54, 'gold3'], [0.34, 'paper3']]);
  const rng = random(120 + step);
  const sparks = [0, 14, 18, 16, 12][step];
  for (let i = 0; i < sparks; i++) {
    const [x, y] = [rng.int(3, 58), rng.int(FLOOR - 14 - step * 9, FLOOR + 4)];
    canvas.set(x, y, rng.pick(['gold3', 'plum3'])).set(x + 1, y - 1, 'gold2');
  }
  if (step > 2) {
    const rise = step - 3;
    puffs(canvas, at(31.5, FLOOR - 4 - rise * 6, ring(6, 9 + rise * 6, 3.4 - rise, 7, 0.5)), [[1, 'ink3'], [0.7, 'stone1', 0.5]]);
  }
  return canvas;
});

const TUFT = sprite(['.xt', 'xtt', 'Rt.'], { x: 'paper3', t: 'rose', R: 'red3' });
const FLASH = sprite(['..g..', '..x..', 'gxxxg', '..x..', '..g..'], { g: 'gold2', x: 'paper3' });
/** 활: 세 칸 네모에 꽂히는 화살 한 무더기. 아래 48줄이 땅이고 위는 떨어질 하늘이다. */
const SHAFTS = [
  [6, 41, 0], [15, 37, 1], [38, 43, 0], [28, 48, 2], [12, 54, 1], [41, 57, 1], [30, 60, 0], [5, 68, 2], [16, 74, 0], [33, 71, 2], [42, 75, 1],
];
const volley = frames(5, (step) => {
  const canvas = new Canvas(48, 80);
  for (const [x, y, wave] of SHAFTS) {
    const age = step - wave;
    if (age <= 0) {
      const height = 12 - age * 22;
      const [ax, ay] = [x + Math.round(height * 0.5), y - height];
      if (ay < 16 || ax > 40) continue;
      for (let i = 0; i < 18; i++) {
        const [tx, ty] = [ax + 5 + Math.round(i * 0.5), ay - 10 - i];
        canvas.set(tx + 1, ty, i < 9 ? 'gold2' : 'goldVeil').set(tx, ty, i < 7 ? 'paper3' : i < 13 ? 'gold3' : 'goldVeil');
      }
      canvas.blit(FALLING_ARROW, ax - 1, ay - 11);
      continue;
    }
    if (step === 4 && wave === 0) {
      canvas.blit(TUFT, x - 1, y - 6);
      continue;
    }
    if (age === 1) oval(canvas, y, 5, 'wood1', 'wood3', false, x);
    canvas.blit(STUCK_ARROW, x - 1, y - 8);
    if (age === 1) canvas.blit(FLASH, x - 3, y - 3);
    if (age === 2) canvas.blit(TUFT, x + 4, y - 9);
  }
  return canvas;
});

// 염주: 둘레 여덟 칸을 덮는 손바닥 하나. 범위와 같은 열일곱 칸을 한 장으로 그려 도트의 크기가 다른 그림과 같다.
const PALM = 272;
const GILT = ['red2', 'gold1', 'gold1', 'gold2', 'gold2', 'gold3', 'gold3', 'paper3'];
/** 손끝이 위를 보는 손가락 다섯. 뿌리, 가운데 마디, 끝의 [x, y, 굵기]. */
const FINGERS = [
  [[106, 152, 21], [100, 102, 19], [96, 54, 16.5]],
  [[137, 148, 22], [138, 90, 20], [139, 32, 17.5]],
  [[168, 150, 21], [174, 98, 19], [180, 48, 16.5]],
  [[196, 162, 18.5], [209, 124, 16.5], [221, 90, 14]],
  [[100, 210, 24], [70, 180, 20], [48, 148, 16.5]],
];
/** 손바닥은 낮고 넓게 깔고, 엄지와 새끼손가락 밑의 두덩만 솟는다. 끝의 수가 솟은 정도다. */
const MOUNDS = [
  [[[116, 166, 36], [176, 166, 36]], 0.5],
  [[[130, 190, 52], [158, 190, 50]], 0.42],
  [[[128, 216, 40], [162, 214, 38]], 0.5],
  [[[110, 196, 30], [116, 222, 30]], 0.86],
  [[[184, 184, 24], [176, 218, 28]], 0.8],
];
const WHEEL = { x: 144, y: 186, radius: 22 };
/** 높이가 이만큼 안으로 비슷한 덩어리는 둥글게 이어 붙인다. 모서리가 서지 않는다. */
const BLEND = 4;
/** 가운데를 두고 `scale`만큼 줄인 손의 높이. 겹친 덩어리 사이가 골이 되어 손금으로 보인다. */
const reliefOf = (scale = 1) => {
  const near = (value) => PALM / 2 + (value - PALM / 2) * scale;
  const parts = [...FINGERS.map((joints) => [joints, 1]), ...MOUNDS].map(([joints, lift]) => ({
    joints: joints.map(([x, y, r]) => [near(x), near(y), r * scale]),
    lift,
  }));
  return (x, y) => {
    let top = 0;
    for (const { joints, lift } of parts) {
      let height = 0;
      for (let i = 1; i < joints.length; i++) {
        const [[x0, y0, r0], [x1, y1, r1]] = [joints[i - 1], joints[i]];
        const [dx, dy] = [x1 - x0, y1 - y0];
        const t = Math.max(0, Math.min(1, ((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy)));
        const radius = r0 + (r1 - r0) * t;
        const off = (x - x0 - dx * t) ** 2 + (y - y0 - dy * t) ** 2;
        if (off < radius * radius) height = Math.max(height, Math.sqrt(radius * radius - off) * lift);
      }
      if (height === 0) continue;
      top = top === 0 ? height : Math.max(top, height) + Math.max(0, BLEND - Math.abs(top - height)) ** 2 / (BLEND * 4);
    }
    return top;
  };
};
/** 손가락을 가로지르는 마디 주름. 두 픽셀 굵기다. */
const creases = (canvas, color) => {
  for (const [root, middle, tip] of FINGERS) {
    for (const [[x0, y0, r0], [x1, y1, r1], t] of [[root, middle, 0.76], [middle, tip, 0.46]]) {
      const long = Math.hypot(x1 - x0, y1 - y0);
      const [ux, uy] = [(x1 - x0) / long, (y1 - y0) / long];
      const half = (r0 + (r1 - r0) * t) * 0.6;
      for (const along of [0, 0.5, 1]) {
        const [x, y] = [x0 + ux * (long * t + along), y0 + uy * (long * t + along)];
        canvas.line(x + uy * half, y - ux * half, x - uy * half, y + ux * half, color);
      }
    }
  }
  return canvas;
};
/** 금빛으로 빚은 손. 왼쪽 위에서 빛을 받고, `glow`만큼 더 밝다. */
const giltHand = (glow = 0) => {
  const relief = reliefOf();
  const canvas = new Canvas(PALM, PALM);
  eachPixel(canvas, (x, y) => {
    if (relief(x, y) === 0) return;
    const [sx, sy] = [relief(x + 1, y) - relief(x - 1, y), relief(x, y + 1) - relief(x, y - 1)];
    const long = Math.hypot(sx, sy, 2);
    canvas.set(x, y, tone(GILT, 0.2 + glow + lambert(-sx / long, -sy / long) * 0.72));
  });
  return creases(canvas, 'gold1').outline('red1').outline('red1');
};
/** 비치는 손. 테두리만 또렷하다. */
const veilHand = (scale) => {
  const relief = reliefOf(scale);
  const canvas = new Canvas(PALM, PALM);
  eachPixel(canvas, (x, y) => {
    if (relief(x, y) > 0) canvas.set(x, y, 'goldVeil');
  });
  return canvas.outline('gold2').outline('gold2');
};
/** 손바닥 가운데의 바퀴. */
const wheel = (canvas, rim, spoke) =>
  eachPixel(canvas, (x, y) => {
    const [dx, dy] = [x - WHEEL.x, y - WHEEL.y];
    const r = Math.hypot(dx, dy);
    const onSpoke = Math.min(Math.abs(dx), Math.abs(dy), Math.abs(dx - dy) / 1.41, Math.abs(dx + dy) / 1.41) < 1.1;
    if (r < 5 || Math.abs(r - WHEEL.radius) < 2.2) canvas.set(x, y, rim);
    else if (onSpoke && r < WHEEL.radius) canvas.set(x, y, spoke);
  });
/** 손이 닿은 땅으로 퍼지는 고리. `streaks`는 고리 안쪽으로 튀는 빛살의 수다. */
const shock = (radius, outer, inner, streaks = 0) => {
  const canvas = new Canvas(PALM, PALM);
  const middle = PALM / 2 - 0.5;
  eachPixel(canvas, (x, y) => {
    const r = Math.hypot(x - middle, y - middle);
    if (r <= radius && r > radius - 5) canvas.set(x, y, r > radius - 2.5 ? outer : inner);
  });
  const rng = random(132);
  for (let i = 0; i < streaks; i++) {
    const angle = ((i + rng.next() * 0.6) / streaks) * TAU;
    const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
    const [near, far] = [radius - 8 - rng.int(8, 30), radius - 8];
    // 옆으로 꼭 한 픽셀을 덧대야 비스듬한 빛살도 두 줄이 어긋나지 않는다.
    const [sx, sy] = Math.abs(cos) > Math.abs(sin) ? [0, 1] : [1, 0];
    canvas.line(middle + cos * (near + 4) + sx, middle + sin * (near + 4) + sy, middle + cos * far + sx, middle + sin * far + sy, 'gold2');
    canvas.line(middle + cos * near, middle + sin * near, middle + cos * far, middle + sin * far, 'paper3');
  }
  return canvas;
};
const TWINKLE = sprite(['.g.', 'gxg', '.g.'], { g: 'gold2', x: 'paper3' });
/** 손이 걷힌 자리에 남아 흩어지는 금가루. 손이 있던 곳은 촘촘하고, 바깥은 고리 안에 드문드문하다. */
const dust = () => {
  const canvas = new Canvas(PALM, PALM);
  const relief = reliefOf();
  const rng = random(131);
  for (let i = 0; i < 520; i++) {
    const [x, y] = [rng.int(6, PALM - 10), rng.int(6, PALM - 10)];
    const keeps = relief(x, y) > 0 ? i % 3 > 0 : i % 5 === 0 && Math.hypot(x - PALM / 2, y - PALM / 2) < 132;
    if (!keeps) continue;
    if (i % 7 === 0) canvas.blit(FLASH, x, y);
    else if (i % 2) canvas.blit(TWINKLE, x, y);
    else canvas.set(x, y, 'gold3');
  }
  return canvas;
};
/** 빈 가장자리를 잘라 낸다. 가운데는 그대로라 장마다 크기가 달라도 같은 자리에 놓인다. */
const trimmed = (canvas) => {
  let [halfX, halfY] = [1, 1];
  eachPixel(canvas, (x, y) => {
    if (!canvas.get(x, y)) return;
    halfX = Math.max(halfX, Math.abs(x - (PALM - 1) / 2) + 0.5);
    halfY = Math.max(halfY, Math.abs(y - (PALM - 1) / 2) + 0.5);
  });
  return new Canvas(halfX * 2, halfY * 2).blit(canvas, halfX - PALM / 2, halfY - PALM / 2);
};
/** 비치는 손이 내려와, 또렷해지며 땅을 치고, 고리가 퍼진 뒤 금가루로 흩어진다. */
const palm = [
  veilHand(0.82),
  wheel(giltHand(), 'red2', 'red1'),
  shock(124, 'gold1', 'gold3', 30).blit(wheel(giltHand(0.1), 'paper3', 'paper3')),
  shock(135, 'gold1', 'gold2').blit(wheel(veilHand(1), 'gold3', 'gold2')),
  dust(),
].map(trimmed);

/** 오브: 사방으로 이어지는 빗줄기 무늬. 왼쪽으로 한 칸 갈 때 아래로 세 칸 내린다. */
const downpour = (seed, [columns, rows], [short, long], [dark, body, tip], thick) => {
  const canvas = new Canvas(96, 128);
  const rng = random(seed);
  for (let i = 0; i < columns * rows; i++) {
    const [column, row] = [i % columns, Math.floor(i / columns)];
    // 바둑판에서 조금씩 어긋나게 놓아 몰리거나 비는 곳이 없다.
    const x = Math.round(((column + ((row * 5) % 7) / 7 + rng.next() * 0.6) * 96) / columns);
    const y = Math.round(((row + rng.next() * 0.9) * 128) / rows);
    const length = rng.int(short, long);
    const spot = (k, side, color) => canvas.set(wrap(x - Math.floor(k / 3) + side, 96), wrap(y + k, 128), color);
    const [vein, head] = (column + row) % 2 ? [body, tip] : ['leaf4', 'leaf5'];
    for (let k = 0; k < length; k++) {
      if (thick && k > length * 0.35) spot(k, 1, dark);
      spot(k, 0, k > length - 5 ? head : k < length * 0.35 ? 'plumVeil' : vein);
    }
    if (thick) spot(length, 0, dark);
  }
  return canvas;
};
const venom = [
  downpour(141, [6, 7], [15, 24], ['plum0', 'plum2', 'plum3'], true),
  downpour(142, [8, 9], [6, 11], ['plum0', 'plum1', 'plum2'], false),
];
const VENOM = { L: 'leaf5', l: 'leaf4', p: 'plum3', P: 'plum2', q: 'plum1', d: 'plum0' };
/** 빗방울이 바닥에서 튀는 물관. */
const venomSplash = [
  ['.............', '........L....', '.......Ld....', '......Ld.....', '.....lLd.....', '....dLLpd....', '..dqPPPPPqd..', '....ddddd....', '.............'],
  ['..L.......L..', '..ld..L..ld..', '...l..ld.l...', '...ld.ld.ld..', '....llLlld...', '..qPpLLLpPq..', '.qPpppppppPq.', '..dqPPPPPqd..', '....ddddd....'],
  ['L.....L......', 'd.....d...L..', '..L.......d..', '..d..........', '...ppppppp...', '.pPq.....qPp.', 'pP.........Pp', '.dPq.....qPd.', '...dddddddd..'],
  ['.............', '.............', '.............', '.L.........L.', '...PPP.PPP...', '.q.........q.', 'q...........q', '.q.........q.', '...qqq.qqq...'],
].map((rows) => sprite(rows, VENOM));

/** 가운데나 발밑이 아닌 곳을 기준으로 놓는 것. */
export const ANCHORS = {
  cavalry: { x: 0.5, y: 1 },
  // 바닥 고리의 가운데가 맞는 칸의 가운데에 온다.
  pillar: { x: 0.5, y: FLOOR / (FLOOR + 10) },
  // 떨어질 하늘을 뺀 아래 세 칸의 가운데.
  volley: { x: 0.5, y: 56 / 80 },
  pillar_top: { x: 0.5, y: 1 },
  venom: { x: 0, y: 0 },
};

export const ultimateEffects = {
  crescent,
  cut: cutOf(false),
  cut_tip: cutOf(true),
  rend,
  fracture: fractureOf(false),
  fracture_tip: fractureOf(true),
  cavalry,
  pillar,
  pillar_top: pillarTop,
  volley,
  palm,
  venom,
  venom_splash: venomSplash,
};
