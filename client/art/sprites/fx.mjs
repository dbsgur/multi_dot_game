import { Canvas, outlinedSprite, sprite } from '../lib/canvas.mjs';
import { random } from '../lib/random.mjs';

export const TAU = Math.PI * 2;
export const frames = (count, paint) => Array.from({ length: count }, (_, i) => paint(i));

export function eachPixel(canvas, visit) {
  for (let y = 0; y < canvas.height; y++) for (let x = 0; x < canvas.width; x++) visit(x, y);
  return canvas;
}

/** 겹친 공 무더기를 바깥 색부터 안쪽 색까지 층층이 칠한다. 불덩이와 먼지에 쓴다. */
export function puffs(canvas, blobs, layers) {
  for (const [scale, color, lift = 0] of layers) {
    for (const [x, y, r] of blobs) {
      if (r * scale >= 0.7) canvas.ellipse(x - lift, y - lift, r * scale, r * scale, color);
    }
  }
  return canvas;
}

/** 왼쪽으로 휘두른 붓 자국. from에서 to까지 두꺼워지고, 꼬리 쪽은 마른 붓처럼 끊긴다. */
function slash(from, to, thickness, dryness) {
  const rng = random(78);
  const bristles = Array.from({ length: 64 }, () => rng.next());
  const canvas = new Canvas(32, 32);
  return eachPixel(canvas, (x, y) => {
    const [dx, dy] = [17.5 - x, y - 15.5];
    const radius = Math.hypot(dx, dy);
    const angle = (Math.atan2(dy, dx) * 180) / Math.PI;
    if (angle < from || angle > to) return;
    const progress = (angle - from) / (to - from);
    const width = thickness * Math.min(1, progress * 1.5) ** 0.8 * Math.min(1, (1 - progress) * 7);
    const depth = 15.4 - radius;
    if (depth < 0 || depth > width) return;
    if (bristles[Math.floor(radius * 2) % 64] < dryness * (1.25 - progress)) return;
    const edge = depth / width;
    canvas.set(x, y, edge < 0.45 ? 'paper3' : edge < 0.72 ? 'blue5' : 'blue3');
  });
}

const slashFrames = [
  slash(-88, -20, 5, 0),
  slash(-84, 58, 9, 0.05),
  slash(-40, 88, 8, 0.28),
  slash(5, 92, 6, 0.45),
];

function burst(inner, outer, points, colors, twist = 0) {
  const canvas = new Canvas(24, 24);
  return eachPixel(canvas, (x, y) => {
    const [dx, dy] = [x - 11.5, y - 11.5];
    const radius = Math.hypot(dx, dy);
    const wave = Math.abs((((Math.atan2(dy, dx) + twist) / TAU) * points + points) % 1 - 0.5) * 2;
    const long = Math.floor(((Math.atan2(dy, dx) + twist) / TAU) * points + points + 0.5) % 2 === 0;
    const reach = inner + (outer * (long ? 1 : 0.66) - inner) * wave ** 2.2;
    colors.forEach(([scale, color]) => {
      if (radius <= reach * scale) canvas.set(x, y, color);
    });
  });
}

const hitFrames = [
  burst(2, 7, 8, [[1, 'gold2'], [0.72, 'paper3']]),
  burst(3.4, 12, 8, [[1, 'red2'], [0.86, 'gold2'], [0.62, 'gold3'], [0.4, 'paper3']], 0.2),
  (() => {
    const canvas = new Canvas(24, 24);
    for (let i = 0; i < 8; i++) {
      const angle = (i / 8) * TAU + 0.2;
      const [near, far] = i % 2 ? [6, 8.5] : [7.5, 11.5];
      const at = (r) => [Math.round(11.5 + Math.cos(angle) * r), Math.round(11.5 + Math.sin(angle) * r)];
      canvas.line(...at(near), ...at(far), i % 2 ? 'gold2' : 'red2').set(...at(far), 'red1');
    }
    return canvas;
  })(),
];

export const ring = (count, radius, size, seed, squash = 1) => {
  const rng = random(seed);
  return Array.from({ length: count }, (_, i) => {
    const angle = (i / count) * TAU + rng.next() * 0.5;
    const r = radius * (0.85 + rng.next() * 0.3);
    return [Math.cos(angle) * r, Math.sin(angle) * r * squash, size * (0.7 + rng.next() * 0.6)];
  });
};
export const at = (cx, cy, blobs) => blobs.map(([x, y, r]) => [cx + x, cy + y, r]);

export const FLAME = [[1.18, 'red1'], [1, 'red2'], [0.78, 'gold1', 0.4], [0.56, 'gold2', 0.8], [0.32, 'gold3', 1]];
export const SMOKE = [[1.12, 'ink2'], [0.92, 'ink3', 0.5], [0.6, 'stone1', 1.2]];

/** 불꽃 혀. 위로 갈수록 가늘어진다. */
const tongues = (cx, base, list) =>
  list.flatMap(([dx, height, width]) =>
    Array.from({ length: height }, (_, i) => {
      const t = i / height;
      return [cx + dx + Math.sin(t * 4 + dx) * 1.6, base - i, width * (1 - t) ** 0.8];
    }),
  );

const fireFrames = [
  puffs(new Canvas(48, 48), at(24, 26, [[0, 0, 6], [-4, 2, 4], [4, 2, 4]]), [...FLAME, [0.62, 'paper3', 0.5]]),
  puffs(new Canvas(48, 48), [...at(24, 27, ring(8, 8, 6, 4)), [24, 27, 9], ...tongues(24, 24, [[-6, 10, 4], [3, 14, 5]])], [
    ...FLAME,
    [0.4, 'paper3', 0.5],
  ]),
  puffs(
    new Canvas(48, 48),
    [...at(24, 29, ring(11, 14, 6, 9, 0.8)), [24, 29, 13], ...tongues(24, 26, [[-13, 11, 4.4], [-5, 20, 6], [5, 23, 6.4], [13, 13, 4.6]])],
    FLAME,
  ),
  (() => {
    const canvas = puffs(new Canvas(48, 48), at(24, 22, ring(9, 15, 5.4, 21, 0.85)), SMOKE);
    return puffs(
      canvas,
      [...at(24, 32, ring(9, 13, 4, 14, 0.5)), ...tongues(24, 30, [[-9, 9, 3], [2, 13, 3.4], [11, 8, 3]])],
      FLAME.slice(0, 4),
    );
  })(),
  (() => {
    const canvas = puffs(new Canvas(48, 48), at(24, 18, ring(7, 14, 3.2, 33, 0.8)), SMOKE);
    const rng = random(8);
    for (let i = 0; i < 14; i++) canvas.set(rng.int(6, 41), rng.int(14, 44), rng.pick(['red2', 'gold1', 'red1']));
    return canvas;
  })(),
];

const ICE = { l: 'paper3', w: 'blue5', m: 'blue4', d: 'blue3', D: 'blue2' };
const crystal = (rows) => outlinedSprite(rows, ICE, 'blue1');
/** 비스듬히 솟은 얼음 기둥 다발. 왼쪽 면이 밝고 오른쪽 면이 어둡다. */
const CRYSTALS = {
  tall: crystal([
    '.....l.....',
    '.....lm....',
    '....llm....',
    '....lwmd...',
    '....lwmd...',
    'l...lwmd...',
    'lw..lwmd..w',
    'lwm.lwmd.wm',
    '.lwmlwmdwmd',
    '.lwmlwmdwmd',
    '..lwlwmdmd.',
    '..lwlwmdmd.',
    '...llwmdD..',
    '...llwmdD..',
    '....lwmD...',
  ]),
  mid: crystal([
    '...l....',
    '...lm...',
    '..llm..w',
    '..lwmdwm',
    'l.lwmdwd',
    'lwlwmdmd',
    '.wlwmdd.',
    '.wlwmdD.',
    '..lwmD..',
  ]),
  small: crystal(['..l..', '..lm.', '.lwmd', '.lwmd', '..wD.']),
};

/** 바닥에 번지는 서리. 판정 범위인 5×5칸에 맞춰 네모지게 퍼지고, 가운데서 여섯 갈래 결정 무늬가 뻗는다. */
function frostGround(canvas, radius, veil, branch) {
  const c = canvas.width / 2 - 0.5;
  const rng = random(61);
  const rim = Array.from({ length: 48 }, () => rng.next());
  eachPixel(canvas, (x, y) => {
    const [dx, dy] = [x - c, y - c];
    const spoke = Math.floor(((Math.atan2(dy, dx) + Math.PI) / TAU) * 47.99);
    const reach = (Math.abs(dx) ** 5 + Math.abs(dy) ** 5) ** (1 / 5);
    if (reach <= radius * (0.88 + rim[spoke] * 0.12)) canvas.set(x, y, veil);
  });
  for (let i = 0; i < 6; i++) {
    const angle = (i / 6) * TAU + 0.26;
    const point = (r, a = angle) => [Math.round(c + Math.cos(a) * r), Math.round(c + Math.sin(a) * r)];
    canvas.line(...point(3), ...point(radius * 0.88), branch);
    for (const r of [0.36, 0.62]) {
      const [x, y] = point(radius * r);
      for (const turn of [-0.8, 0.8]) {
        const reach = radius * 0.2;
        canvas.line(x, y, Math.round(x + Math.cos(angle + turn) * reach), Math.round(y + Math.sin(angle + turn) * reach), branch);
      }
    }
  }
  return canvas;
}

const CRYSTAL_SPOTS = [
  [42, 16, 'mid'], [12, 18, 'small'], [67, 20, 'mid'], [25, 27, 'tall'], [53, 32, 'tall'], [9, 40, 'mid'], [36, 41, 'small'],
  [72, 46, 'small'], [22, 53, 'mid'], [44, 55, 'tall'], [64, 62, 'tall'], [12, 68, 'tall'], [33, 71, 'mid'], [53, 75, 'small'],
];

/** 결정을 바닥에서 rise 비율만큼만 솟은 모습으로 심는다. */
function plant(canvas, rise) {
  for (const [x, y, kind] of CRYSTAL_SPOTS) {
    const shape = CRYSTALS[kind];
    const shown = Math.max(2, Math.round(shape.height * rise));
    canvas.blit(new Canvas(shape.width, shown).blit(shape), x - (shape.width >> 1), y - shown);
  }
  return canvas;
}

const iceFrames = [
  frostGround(new Canvas(80, 80), 22, 'frostVeil', 'blue5'),
  plant(frostGround(new Canvas(80, 80), 38, 'frostVeil', 'blue5'), 0.5),
  plant(frostGround(new Canvas(80, 80), 40, 'frostVeil', 'blue5'), 1),
  (() => {
    const canvas = frostGround(new Canvas(80, 80), 40, 'frostVeil', 'blue4');
    const rng = random(90);
    for (const [x, y] of CRYSTAL_SPOTS) {
      for (let i = 0; i < 4; i++) {
        const [sx, sy] = [x + rng.int(-6, 6), y - rng.int(0, 12)];
        canvas.set(sx, sy, 'paper3').set(sx + 1, sy + 1, 'blue4').set(sx, sy + 1, 'blue5');
      }
    }
    return canvas;
  })(),
];

const LEAF = [
  sprite(['.gG', 'glG', 'gg.'], { g: 'jade2', G: 'jade3', l: 'paper3' }),
  sprite(['GG.', 'glg', '.gg'], { g: 'jade2', G: 'jade3', l: 'paper3' }),
];

/** 몸을 감고 오르는 바람과 잎. 뒤로 돌아간 부분은 흐리게 그려 감긴 느낌을 낸다. */
function breeze(step) {
  const canvas = new Canvas(32, 32);
  const [from, to] = [[0, 0.4], [0.08, 0.72], [0.34, 1], [0.7, 1]][step];
  for (const strand of [0, Math.PI]) {
    for (let t = from; t < to; t += 0.004) {
      const angle = t * TAU * 1.4 + strand + step * 0.35;
      const x = 15.5 + Math.cos(angle) * (14 - t * 5);
      const y = 28 - t * 25 + Math.sin(angle) * 3.2;
      const front = Math.sin(angle) > -0.15;
      const width = 2.4 * Math.sin((Math.PI * (t - from)) / (to - from));
      for (let w = 0; w <= width; w++) {
        const color = !front ? 'jadeVeil' : w === 0 ? 'paper3' : w === 1 ? 'jade3' : 'jade2';
        canvas.set(Math.round(x), Math.round(y) + w, color);
      }
    }
  }
  const leaves = [[4, 27, 0], [26, 24, 1], [8, 17, 1], [23, 13, 0], [16, 30, 0]];
  leaves.forEach(([x, y, kind], i) => {
    const top = y - step * 5;
    if (top > 1 && (step < 3 || i % 2 === 0)) canvas.blit(LEAF[(kind + step) % 2], x + (step % 2 ? 1 : -1) - 1, top - 1);
  });
  return canvas;
}

/** 몸 앞에 겹쳐 뜨는 비치는 방패. 안쪽을 비워 캐릭터가 보이게 한다. glint는 빛줄기 위치. */
function shield(scale, rim, glint) {
  const canvas = new Canvas(32, 32);
  const halfWidth = (v) => (v < 0.55 ? 1 : Math.sqrt(Math.max(0, 1 - ((v - 0.55) / 0.45) ** 2)));
  const cover = (x, y, inset) => {
    const [w, h] = [13 * scale - inset, 30 * scale - inset * 2];
    const v = (y - 15.5) / h + 0.5;
    return v >= 0 && v <= 1 && Math.abs(x - 15.5) <= w * halfWidth(v);
  };
  return eachPixel(canvas, (x, y) => {
    if (!cover(x, y, 0)) return;
    const boss = Math.hypot(x - 15.5, y - 14.5);
    if (!cover(x, y, 1)) canvas.set(x, y, 'ink2');
    else if (!cover(x, y, 3)) canvas.set(x, y, x + y < 31 ? rim : 'gold1');
    else if (!cover(x, y, 4)) canvas.set(x, y, 'ink2');
    else if (Math.abs(x + y - glint) < 2) canvas.set(x, y, 'mist');
    else if (Math.abs(boss - 5) < 0.6) canvas.set(x, y, 'goldVeil');
  });
}

const guardFrames = [shield(0.72, 'gold2', 14), shield(1, 'gold3', 24), shield(1, 'gold2', 38)];

const SLAM = 112;
const HALF = SLAM / 2;

/** 가운데에서 사각형 범위 끝까지 갈라지는 금. 끝으로 갈수록 가늘어진다. */
export function fissures(canvas, reach, colors, seed) {
  const half = canvas.width / 2;
  const rng = random(seed);
  const crack = (x, y, heading, length, width) => {
    let turn = heading;
    for (let walked = 0; walked < length; ) {
      const stride = 4 + rng.next() * 4;
      turn = heading + (rng.next() - 0.5) * 1.1;
      const [nx, ny] = [x + Math.cos(turn) * stride, y + Math.sin(turn) * stride];
      const left = 1 - walked / length;
      if (Math.max(Math.abs(nx - half), Math.abs(ny - half)) > half - 3) return;
      if (width * left > 1.4) canvas.line(x, y + 1, nx, ny + 1, colors[1]).line(x + 1, y, nx + 1, ny, colors[0]);
      canvas.line(x, y, nx, ny, colors[0]);
      if (width > 2 && rng.next() < 0.3) crack(nx, ny, heading + (rng.next() < 0.5 ? 0.9 : -0.9), length * 0.3, 1);
      [x, y] = [nx, ny];
      walked += stride;
    }
  };
  for (let i = 0; i < 9; i++) {
    const angle = (i / 9) * TAU + rng.next() * 0.4;
    crack(half + Math.cos(angle) * 3, half + Math.sin(angle) * 3, angle, 60 * (half / 56) * reach * (0.8 + rng.next() * 0.3), 3);
  }
  return canvas;
}

/** 모서리가 둥근 사각형을 따라 이는 흙먼지. 판정 범위가 정사각형이라 원으로 그리면 범위를 속이게 된다. */
export function dust(reach, size, count, seed, center = HALF) {
  const rng = random(seed);
  return Array.from({ length: count }, () => {
    const angle = rng.next() * TAU;
    const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
    const square = 1 / (Math.abs(cos) ** 6 + Math.abs(sin) ** 6) ** (1 / 6);
    const r = reach * square * (0.8 + rng.next() * 0.22);
    return [center + cos * r, center + sin * r, size * (0.45 + rng.next() * 0.75)];
  });
}

export const DUST = [[1.12, 'ink3'], [0.96, 'stone1', 0.3], [0.78, 'stone2', 1.2], [0.42, 'stone3', 2.4]];
export const DEBRIS = [
  sprite(['..kkk.', '.klssk', 'klssdk', 'kssddk', '.kkkk.'], { k: 'ink', s: 'stone2', l: 'paper1', d: 'stone1' }),
  sprite(['.kk.', 'klsk', 'ksdk', '.kk.'], { k: 'ink', s: 'stone2', l: 'stone3', d: 'stone1' }),
];
export function debris(canvas, reach, seed) {
  const half = canvas.width / 2;
  const rng = random(seed);
  for (let i = 0; i < 18; i++) {
    const angle = (i / 18) * TAU + rng.next() * 0.3;
    const r = reach * (0.55 + rng.next() * 0.5);
    canvas.blit(DEBRIS[i % 2], Math.round(half + Math.cos(angle) * r) - 2, Math.round(half + Math.sin(angle) * r) - 6);
  }
  return canvas;
}

const slamFrames = [
  puffs(
    fissures(new Canvas(SLAM, SLAM), 0.6, ['ink', 'red2'], 5),
    [[HALF, HALF, 13], ...at(HALF, HALF, ring(9, 12, 6, 2))],
    [[1.15, 'red1'], [1, 'red2'], [0.78, 'gold2'], [0.5, 'paper3']],
  ),
  debris(puffs(fissures(new Canvas(SLAM, SLAM), 0.9, ['ink', 'red2'], 5), dust(34, 8, 54, 3), DUST), 36, 6),
  debris(puffs(fissures(new Canvas(SLAM, SLAM), 1, ['ink', 'red2'], 5), dust(50, 7, 72, 4), DUST), 50, 7),
  puffs(fissures(new Canvas(SLAM, SLAM), 1, ['ink2', 'red1'], 5), dust(53, 3.4, 46, 8), DUST.slice(0, 3)),
];

/** 내려치기 예고. 붓으로 그은 네모 테두리가 실제 피해 범위와 같다. */
function slamWarning(deep) {
  const canvas = new Canvas(SLAM, SLAM, deep ? 'emberVeilDeep' : 'emberVeil');
  const rng = random(deep ? 41 : 40);
  const wobble = Array.from({ length: SLAM * 4 }, () => rng.next());
  const line = deep ? 'red3' : 'red2';
  eachPixel(canvas, (x, y) => {
    const edge = Math.min(x, y, SLAM - 1 - x, SLAM - 1 - y);
    const rough = wobble[((x >> 2) * 3 + (y >> 2) * 5) % wobble.length];
    if (edge < 2 || (edge < 3 + (deep ? 1 : 0) && rough > 0.35)) canvas.set(x, y, line);
    else if (edge === 6 && ((x + y) >> 2) % 3) canvas.set(x, y, line);
  });
  // 이무기가 똬리를 튼 자리를 뜻하는 소용돌이.
  for (let t = 0; t < 1; t += 0.0008) {
    const angle = t * TAU * 2.6 + (deep ? 0.5 : 0);
    const r = 5 + t * 34;
    const half = 1.9 * Math.sin(Math.PI * Math.min(1, t * 1.1 + 0.05));
    for (let w = -half; w <= half; w += 0.5) {
      canvas.set(Math.round(HALF - 0.5 + Math.cos(angle) * (r + w)), Math.round(HALF - 0.5 + Math.sin(angle) * (r + w)), line);
    }
  }
  return canvas;
}

const STAR = sprite(['..g..', '..x..', 'gxXxg', '..x..', '..g..'], { g: 'gold2', x: 'gold3', X: 'paper3' });
const SPARK = sprite(['.g.', 'gxg', '.g.'], { g: 'gold2', x: 'paper3' });

/** 발밑 고리에서 빛기둥이 솟고 별이 떠오른다. */
function levelUp(step) {
  const canvas = new Canvas(32, 48);
  const height = [14, 36, 42, 0][step];
  const half = [9, 8, 5, 0][step];
  for (let y = 0; y < height; y++) {
    for (let x = -half; x <= half; x++) {
      const near = Math.abs(x) < half * 0.4;
      if ((x * 5 + 70) % 4 === 0 && y > height * 0.55) continue;
      canvas.set(16 + x, 42 - y, near ? 'goldVeil' : 'mist');
    }
  }
  const spread = [8, 13, 15, 15][step];
  eachPixel(canvas, (x, y) => {
    const distance = Math.hypot((x - 15.5) / spread, (y - 42.5) / (spread * 0.34));
    const broken = step === 3 && (x >> 1) % 3 === 0;
    if (distance <= 1 && distance > 0.74 && !broken) canvas.set(x, y, distance > 0.88 ? 'gold1' : 'gold3');
  });
  const stars = [
    [[8, 34, 1], [23, 36, 1]],
    [[5, 26, 0], [25, 20, 0], [11, 12, 1], [21, 32, 1]],
    [[4, 14, 0], [26, 10, 0], [15, 4, 0], [9, 24, 1], [24, 26, 1]],
    [[5, 6, 1], [26, 3, 1], [15, 10, 1], [8, 20, 1], [23, 17, 1]],
  ][step];
  for (const [x, y, small] of stars) canvas.blit(small ? SPARK : STAR, x - (small ? 1 : 2), y - (small ? 1 : 2));
  return canvas;
}

/** 이름마다 장면 목록. 기준점은 levelup만 아래 가운데, 나머지는 가운데. */
export const effects = {
  slash: slashFrames,
  hit: hitFrames,
  fire: fireFrames,
  ice: iceFrames,
  heal: frames(4, breeze),
  guard: guardFrames,
  slam: slamFrames,
  slam_warning: [slamWarning(false), slamWarning(true)],
  levelup: frames(4, levelUp),
};
