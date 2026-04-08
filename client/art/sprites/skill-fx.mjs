import { Canvas, outlinedSprite, sprite } from '../lib/canvas.mjs';
import { random } from '../lib/random.mjs';
import { DUST, FLAME, SMOKE, TAU, at, debris, dust, eachPixel, fissures, frames, puffs, ring } from './fx.mjs';

const STEEL = ['paper3', 'blue5', 'blue3'];
const DEG = Math.PI / 180;

/**
 * 붓으로 그은 둥근 자국을 canvas에 더한다. 각도는 왼쪽이 0, 아래가 90이고 from에서 to로 갈수록 두껍다.
 * dryness가 클수록 꼬리가 마른 붓처럼 끊긴다. colors는 바깥에서 안쪽 순서.
 */
function brush(canvas, { radius, from, to, thickness, dryness = 0, colors = STEEL, seed = 78 }) {
  const [cx, cy] = [canvas.width / 2 - 0.5, canvas.height / 2 - 0.5];
  const rng = random(seed);
  const bristles = Array.from({ length: 64 }, () => rng.next());
  return eachPixel(canvas, (x, y) => {
    const [dx, dy] = [cx - x, y - cy];
    const depth = radius - Math.hypot(dx, dy);
    if (depth < 0 || depth > thickness) return;
    const angle = (((Math.atan2(dy, dx) / DEG - from) % 360) + 360) % 360;
    if (angle > to - from) return;
    const progress = angle / (to - from);
    const width = thickness * Math.min(1, progress * 1.5) ** 0.8 * Math.min(1, (1 - progress) * 7);
    if (depth > width || bristles[Math.floor((radius - depth) * 2) % 64] < dryness * (1.25 - progress)) return;
    const edge = depth / width;
    canvas.set(x, y, colors[edge < 0.45 ? 0 : edge < 0.72 ? 1 : 2]);
  });
}

const arc = [
  { from: -90, to: -25, thickness: 10 },
  { from: -86, to: 55, thickness: 15, dryness: 0.05 },
  { from: -45, to: 90, thickness: 13, dryness: 0.3 },
  { from: 10, to: 94, thickness: 9, dryness: 0.5 },
].map((stroke) => brush(new Canvas(80, 80), { radius: 39.5, ...stroke }));

/** 몸을 축으로 도는 자국. 팔 두 개가 돌면서 마른다. */
const whirlOf = (size) =>
  [
    { turn: 0, reach: 0.72, thickness: 0.2 },
    { turn: 65, reach: 0.95, thickness: 0.26, dryness: 0.04 },
    { turn: 130, reach: 1, thickness: 0.22, dryness: 0.28 },
    { turn: 190, reach: 1, thickness: 0.14, dryness: 0.52 },
  ].map(({ turn, reach, thickness, dryness }) => {
    const canvas = new Canvas(size, size);
    const stroke = { radius: (size / 2 - 0.5) * reach, thickness: (size / 2) * thickness, dryness };
    for (const arm of [0, 180]) {
      brush(canvas, { ...stroke, from: turn + arm, to: turn + arm + 150 });
      // 안쪽에 옅은 자국을 하나 더 두어 가운데가 비어 보이지 않게 한다.
      const inner = { radius: stroke.radius * 0.62, thickness: stroke.thickness * 0.6, dryness: 0.25, colors: ['mist', 'mist', 'frostVeil'] };
      brush(canvas, { ...inner, from: turn + arm + 60, to: turn + arm + 170 });
    }
    return canvas;
  });

/** 한 칸짜리 직선 자국. 결이 칸 전체를 가로지르거나 16픽셀마다 되풀이되어 이어 붙여도 틈이 없다. */
const lineRow = (step, y, x) => {
  const off = Math.abs(y - 7.5);
  const ripple = Math.sin((x / 16) * TAU + y) * 0.6;
  if (step === 0) return off < 1 ? 'paper3' : off < 2 ? 'blue4' : null;
  if (step === 1) return off < 2.6 ? 'paper3' : off + ripple < 4 ? 'blue5' : off + ripple < 5.2 ? 'blue3' : null;
  if (step === 2) {
    if (off < 1) return 'paper3';
    return off < 4 && (x + y * 5) % 16 < 10 ? (off < 2.5 ? 'blue5' : 'blue3') : null;
  }
  return off < 4 && y % 2 === 0 && (x + y * 3) % 16 < 6 ? 'blue4' : null;
};
const paint = (canvas, x, y, color) => color && canvas.set(x, y, color);
const line = frames(4, (step) => {
  const canvas = new Canvas(16, 16);
  return eachPixel(canvas, (x, y) => paint(canvas, x, y, lineRow(step, y, x)));
});
/** 직선 자국의 끝. 오른쪽으로 뾰족해진다. */
const lineTip = frames(4, (step) => {
  const canvas = new Canvas(16, 16);
  return eachPixel(canvas, (x, y) => {
    const off = Math.abs(y - 7.5);
    const half = 5.2 * (1 - (x / 15.5) ** 1.6);
    if (off <= half) paint(canvas, x, y, lineRow(step, y, x));
  });
});

const thrust = [
  { from: 26, to: 46, half: 3 },
  { from: 1, to: 46, half: 5.4 },
  { from: 0, to: 30, half: 2.6, dry: true },
].map(({ from, to, half, dry }) => {
  const canvas = new Canvas(48, 16);
  return eachPixel(canvas, (x, y) => {
    if (x < from || x > to) return;
    const t = (x - from) / (to - from);
    const width = half * Math.min(1, t * 1.6) ** 0.9 * Math.min(1, (1 - t) * 3.2) ** 0.7;
    const off = Math.abs(y - 7.5);
    if (off > width || (dry && (y % 2 === 0 || (x + y * 7) % 11 < 3))) return;
    canvas.set(x, y, off < width * 0.45 ? 'paper3' : off < width * 0.75 ? 'blue5' : 'blue3');
  });
});

const KNUCKLES = sprite(
  [
    '..ddddddd......',
    '.dyyyyyggdd....',
    'dxyyyggggggddd.',
    'dddddddgggggood',
    'dxyyygdggggggod',
    'dxyygggdggggood',
    'ddddddddgggggod',
    'dxyyygddgggoood',
    'dddddddyydgoood',
    'dxyyggdyyygdod.',
    '.ddddddyyyddd..',
    '.......ddd.....',
  ],
  { d: 'red0', o: 'gold1', g: 'gold2', y: 'gold3', x: 'paper3' },
);
/** 주먹 자국 주위로 퍼지는 충격. 정해진 갈래마다 짧은 선을 긋는다. */
function rays(canvas, cx, cy, near, far, count, colors, twist = 0) {
  for (let i = 0; i < count; i++) {
    const angle = (i / count) * TAU + twist;
    const point = (r) => [Math.round(cx + Math.cos(angle) * r), Math.round(cy + Math.sin(angle) * r)];
    canvas.line(...point(near), ...point(i % 2 ? far : near + (far - near) * 0.6), colors[i % colors.length]);
  }
  return canvas;
}
const speedLines = (canvas, x, rows, color) => {
  rows.forEach(([y, from, length]) => canvas.line(x + from, y, x + from + length, y, color));
  return canvas;
};
const fist = [
  speedLines(new Canvas(32, 32), 0, [[10, 24, 7], [15, 26, 5], [20, 24, 7]], 'gold3').blit(KNUCKLES, 11, 9),
  speedLines(rays(new Canvas(32, 32), 8, 15.5, 9, 15, 14, ['gold3', 'paper3', 'red2']), 0, [[9, 21, 9], [15, 22, 9], [21, 21, 9]], 'gold3').blit(
    KNUCKLES,
    4,
    9,
  ),
  rays(new Canvas(32, 32), 8, 15.5, 12, 15.5, 14, ['gold2', 'red2'], 0.2),
];

const arrowOf = (flutter) =>
  outlinedSprite(
    [
      flutter ? 'RR.RR...........m....' : '.RR.RR..........m....',
      '.rR.rR..........mww..',
      'hhhhhhhhhhhhhhhhwwwxx',
      '.rr.rr..........mmm..',
      flutter ? '.rr.rr..........m....' : 'rr.rr...........m....',
    ],
    { R: 'red3', r: 'red2', x: 'paper3', h: 'wood5', m: 'blue3', w: 'blue5' },
    'ink',
  );
const arrow = [arrowOf(false), arrowOf(true)];

/** 오른쪽으로 날아가는 불덩이. 꼬리가 위아래로 흔들린다. */
const boltFire = frames(3, (step) => {
  const tail = Array.from({ length: 9 }, (_, i) => [
    21 - i * 2.2,
    8 + Math.sin(i * 0.9 + (step * TAU) / 3) * (i * 0.24),
    5.6 * (1 - i / 9) ** 0.75,
  ]);
  return puffs(new Canvas(30, 17), tail.reverse(), [...FLAME, [0.36, 'paper3', -0.6]]);
});
const ICICLE = outlinedSprite(
  [
    '...lll.............',
    '.llwwwlll..........',
    'lwwwwwwwwlll.......',
    '.lwwlllllllwwlll...',
    'mwwlwwwwwwwwwwwwlll',
    '.mmmmmmmmmmmmmnn...',
    'mnnmmmmmnnnn.......',
    '..nnnnn............',
  ],
  { l: 'paper3', w: 'blue5', m: 'blue4', n: 'blue3' },
  'blue1',
);
const boltIce = frames(3, (step) => {
  const canvas = new Canvas(30, 13);
  const rng = random(17 + step);
  for (let i = 0; i < 7; i++) canvas.set(rng.int(0, 11), rng.int(1, 11), rng.pick(['paper3', 'blue4', 'blue5']));
  return canvas.line(1 + step, 6, 9, 6, 'blue4').line(4, 4 + (step % 2), 9, 4, 'blue3').blit(ICICLE, 8, 1);
});
/** 오른쪽으로 날아가는 검은 탄. 어두운 땅에서도 보이게 둘레를 보랏빛으로 두르고, 뒤로 연기가 흩어진다. */
const boltOrb = frames(3, (step) => {
  const canvas = new Canvas(28, 17);
  const wave = (i) => Math.sin(i * 1.2 + (step * TAU) / 3);
  const smoke = Array.from({ length: 6 }, (_, i) => [3 + i * 2.6, 8 + wave(i) * (2.2 - i * 0.3), 0.8 + i * 0.36]);
  puffs(canvas, smoke, [[1.7, 'plumVeil'], [1, 'plum1'], [0.55, 'ink']]);
  // 머리가 굵고 꼬리로 갈수록 가늘어지는 혜성 꼴.
  const body = Array.from({ length: 8 }, (_, i) => [11.5 + i * 1.5, 8, 0.9 + i * 0.33]);
  puffs(canvas, body, [[1.9, 'plumVeil'], [1.5, step === 1 ? 'rose' : 'plum3'], [1.22, 'plum1'], [1, 'ink']]);
  return canvas.set(22 + (step % 2), 7, 'plum2');
});

/** 하늘에서 발밑으로 꺾여 내리는 번개의 꺾인 점들. 기준점은 아래 가운데. */
const BOLT_PATH = [[21, 0], [14, 11], [20, 17], [11, 30], [18, 35], [13, 47], [17, 50], [15.5, 59]];
const BRANCHES = [[[14, 11], [7, 17], [9, 21], [4, 27]], [[18, 35], [25, 41], [23, 45], [28, 50]]];
function lightning(canvas, path, width, color) {
  for (let i = 1; i < path.length; i++) {
    for (let w = -width; w <= width; w += 0.5) canvas.line(path[i - 1][0] + w, path[i - 1][1], path[i][0] + w, path[i][1], color);
  }
  return canvas;
}
const flashRing = (canvas, spread, colors) =>
  eachPixel(canvas, (x, y) => {
    const d = Math.hypot((x - 15.5) / spread, (y - 58) / (spread * 0.36));
    if (d <= 1 && d > 0.7) canvas.set(x, y, colors[d > 0.86 ? 0 : 1]);
  });
const thunder = [
  lightning(new Canvas(32, 64), BOLT_PATH.slice(0, 6), 0, 'gold3'),
  (() => {
    const canvas = new Canvas(32, 64);
    for (const branch of BRANCHES) lightning(canvas, branch, 0.5, 'gold2');
    lightning(canvas, BOLT_PATH, 3, 'gold1');
    lightning(canvas, BOLT_PATH, 2, 'gold3');
    lightning(canvas, BOLT_PATH, 1, 'paper3');
    return puffs(canvas, [[15.5, 58, 7], [9, 60, 3], [22, 60, 3]], [[1, 'gold2'], [0.75, 'gold3'], [0.5, 'paper3']]);
  })(),
  flashRing(lightning(lightning(new Canvas(32, 64), BOLT_PATH, 1, 'gold2'), BOLT_PATH, 0, 'paper3'), 14, ['gold2', 'gold3']),
  (() => {
    const canvas = flashRing(new Canvas(32, 64), 15.5, ['gold1', 'gold2']);
    const rng = random(12);
    for (let i = 0; i < 12; i++) canvas.set(rng.int(6, 25), rng.int(40, 60), rng.pick(['gold3', 'gold2', 'gold1']));
    return canvas;
  })(),
];

const AREA = 112;
const HALF = AREA / 2;
const BOULDER = outlinedSprite(
  [
    '....aaaa....',
    '..aabbbbcc..',
    '.aabbcbbbcc.',
    '.abbbbbbcbc.',
    'aabcbbbbbbce',
    'abbbbbccbbce',
    'abbcbbbbbcce',
    'abbbbbbbbcee',
    '.bcbbccbbce.',
    '.bbbbbbbcee.',
    '..ccbbccee..',
    '....eeee....',
  ],
  { a: 'red3', b: 'stone1', c: 'ink3', e: 'ink2' },
  'ink',
);
/** 오른쪽 위에서 떨어지는 별. */
const falling = (x, y, tail) => {
  const blobs = Array.from({ length: tail }, (_, i) => [x + i * 2.6, y - i * 2.9 + Math.sin(i * 1.7), 8 * (1 - i / tail) ** 0.7]);
  return puffs(new Canvas(AREA, AREA), blobs.reverse(), FLAME).blit(BOULDER, Math.round(x) - 8, Math.round(y) - 6);
};
const meteor = [
  falling(82, 24, 10),
  falling(62, 48, 18),
  puffs(
    fissures(new Canvas(AREA, AREA), 0.7, ['ink', 'red2'], 11),
    [...dust(32, 11, 30, 13), ...at(HALF, HALF, ring(8, 13, 10, 19)), [HALF, HALF, 10]],
    [...FLAME, [0.2, 'paper3', 1]],
  ),
  (() => {
    const canvas = puffs(fissures(new Canvas(AREA, AREA), 1, ['ink', 'red2'], 11), dust(48, 8, 58, 14), SMOKE);
    return debris(puffs(canvas, dust(30, 8, 34, 15), FLAME.slice(0, 4)), 40, 16);
  })(),
  (() => {
    const canvas = puffs(fissures(new Canvas(AREA, AREA), 1, ['ink2', 'red1'], 11), dust(51, 4, 44, 17), SMOKE);
    const rng = random(18);
    for (let i = 0; i < 40; i++) canvas.set(rng.int(14, 97), rng.int(14, 97), rng.pick(['red2', 'gold1', 'gold2', 'red1']));
    return canvas;
  })(),
];

const PILLAR = outlinedSprite(
  [
    '.....aa.....',
    '....aabb....',
    '....abbc....',
    '...aabbc....',
    '...abbbcc...',
    '...abcbbc...',
    '..aabbbbc...',
    '..abbbbcc...',
    '..abbcbbcc..',
    '..aabbbbcc..',
    '..abbbbbcc..',
    '.aabbcbbbcc.',
    '.abbbbbbccc.',
    '.abbbbcbbcc.',
    '.aabbbbbbce.',
    '.abbcbbbccc.',
    'aabbbbbbbcce',
    'abbbbbcbbcce',
    'abbcbbbbccee',
    'aabbbbbbbcce',
    'abbbbcbbccee',
    'abbbbbbbccee',
  ],
  { a: 'paper1', b: 'stone2', c: 'stone1', e: 'ink3' },
  'ink',
);
const CRAG = outlinedSprite(['..a..', '.abc.', '.abc.', 'aabcc', 'abbce', 'abbce'], { a: 'paper1', b: 'stone2', c: 'stone1', e: 'ink3' }, 'ink');
/** 기준점은 아래 가운데. rise만큼만 땅 위로 솟는다. */
const pillar = (rise, clods) => {
  const canvas = new Canvas(32, 40);
  const grow = (shape, x, base) => {
    const shown = Math.round(shape.height * rise);
    if (shown > 1) canvas.blit(new Canvas(shape.width, shown).blit(shape), x, base - shown);
  };
  grow(CRAG, 3, 35);
  grow(CRAG, 22, 35);
  grow(PILLAR, 9, 37);
  return puffs(canvas, clods, [[1.12, 'wood0'], [0.95, 'wood1'], [0.7, 'wood2', 0.5], [0.35, 'wood3', 1]]);
};
const stone = [
  pillar(0.3, [[8, 36, 3], [16, 37, 4], [24, 36, 3], [4, 33, 1.4], [28, 32, 1.4]]),
  pillar(1, [[6, 36, 3], [12, 37, 3], [20, 37, 3], [26, 36, 3], [2, 28, 1.6], [30, 26, 1.6], [7, 20, 1.2], [26, 16, 1.2]]),
  pillar(1, [[5, 37, 2], [27, 37, 2]]),
  (() => {
    const canvas = puffs(new Canvas(32, 40), [[7, 34, 3.4], [15, 33, 4.4], [24, 34, 3.4], [12, 26, 2], [21, 25, 2]], DUST.slice(0, 3));
    return canvas.blit(new Canvas(CRAG.width, 5).blit(CRAG), 5, 34).blit(new Canvas(CRAG.width, 4).blit(CRAG), 19, 35);
  })(),
];

export const FALLING_ARROW = outlinedSprite(
  ['.....rr', '....rRr', '....hr.', '....h..', '...h...', '...h...', '..h....', '..h....', '.xh....', 'xxx....', 'wx.....'],
  { r: 'red2', R: 'red3', h: 'wood4', x: 'paper3', w: 'blue4' },
  'ink',
);
export const STUCK_ARROW = outlinedSprite(['...rr', '..rRr', '..hr.', '..h..', '.h...', '.h...', 'h....'], { r: 'red2', R: 'red3', h: 'wood4' }, 'ink');
/** 7×7칸에 고르게 흩은 화살 자리. 격자에서 조금씩 어긋나게 놓아 빈 곳이 없다. */
const ARROW_SPOTS = (() => {
  const rng = random(27);
  return Array.from({ length: 30 }, (_, i) => {
    const [col, row] = [i % 6, Math.floor(i / 6)];
    return [8 + col * 18 + rng.int(-4, 4) + (row % 2) * 6, 22 + row * 20 + rng.int(-5, 5), rng.int(0, 2)];
  });
})();
const rain = frames(4, (step) => {
  const canvas = new Canvas(AREA, AREA);
  const landed = (wave) => step > wave;
  for (const [x, y, wave] of ARROW_SPOTS) {
    if (step === 3 && wave === 0) continue;
    if (landed(wave)) {
      if (step === wave + 1) puffs(canvas, [[x - 2, y, 2.4], [x + 3, y, 2]], [[1, 'wood2'], [0.6, 'wood4', 0.4]]);
      canvas.blit(STUCK_ARROW, x - 1, y - 8);
    } else {
      const height = (wave - step) * 24 + 10;
      const [ax, ay] = [x + Math.round(height * 0.5), y - height];
      canvas.line(ax + 7, ay - 11, ax + 11, ay - 19, 'mist').blit(FALLING_ARROW, ax - 1, ay - 11);
    }
  }
  return canvas;
});

// 풀밭 위에서도 보이게 보라를 바탕으로 하고 독기만 풀빛으로 올린다.
const VENOM = [[1.16, 'plum0'], [1, 'plum1'], [0.76, 'plum2', 0.5], [0.42, 'plum3', 1.2]];
const BUBBLE = [[1.2, 'leaf1'], [0.9, 'leaf4'], [0.45, 'leaf5', 0.4]];
const poison = [
  puffs(puffs(new Canvas(32, 32), at(16, 20, [[0, 0, 5], [-4, 2, 3], [4, 2, 3]]), VENOM), [[9, 14, 1.6], [23, 12, 1.4]], BUBBLE),
  puffs(puffs(new Canvas(32, 32), [...at(16, 18, ring(7, 7, 4.6, 5)), [16, 18, 6]], VENOM), [[7, 9, 2], [24, 7, 1.6], [16, 5, 1.4]], BUBBLE),
  puffs(puffs(new Canvas(32, 32), at(16, 16, ring(8, 10, 4, 6)), VENOM), [[16, 16, 2.2], [11, 5, 1.6], [25, 20, 1.6]], BUBBLE),
  puffs(puffs(new Canvas(32, 32), at(16, 13, ring(7, 11, 2.2, 7)), VENOM.slice(0, 3)), [[14, 14, 1.4], [21, 4, 1.2]], BUBBLE),
];

const DROP = sprite(['.r.', 'rRd', '.d.'], { r: 'red2', R: 'red3', d: 'red1' });
const GORE = [[1.15, 'red0'], [1, 'red1'], [0.78, 'red2', 0.3], [0.34, 'red3', 0.9]];
/** 베인 자리에서 튀는 핏방울. 위로 튀었다가 떨어진다. */
const blood = [
  puffs(new Canvas(24, 24), [[10, 13, 2.2], [13, 12, 2.4], [17, 8, 1.2], [8, 10, 1.3], [12, 6, 1]], GORE),
  puffs(new Canvas(24, 24), [[11, 14, 2.6], [15, 13, 2.8], [8, 16, 1.8], [19, 6, 1.7], [4, 8, 1.5], [12, 4, 1.4], [21, 12, 1.1], [7, 3, 0.9], [16, 2, 0.8]], GORE),
  (() => {
    const canvas = puffs(new Canvas(24, 24), [[12, 18, 1.8], [20, 11, 1.1], [3, 14, 1.1]], GORE);
    for (const [x, y] of [[6, 18], [15, 14], [18, 19], [9, 9]]) canvas.blit(DROP, x, y);
    return canvas;
  })(),
];

const PETAL = { t: 'rose', x: 'paper3', R: 'red3', r: 'red2' };
const PETALS = [
  sprite(['..xx.', '.xttt', 'xtttR', '.RRr.'], PETAL),
  sprite(['.xx.', 'xttt', 'xttR', '.tRr', '..r.'], PETAL),
  sprite(['xxt.', 'xttR', '.tRr'], PETAL),
];
const petals = frames(4, (step) => {
  const canvas = new Canvas(48, 48);
  const [reach, dryness] = [[13, 0], [21, 0.1], [23, 0.4], [23.5, 0.75]][step];
  for (const arm of [0, 120, 240]) {
    if (step < 3) brush(canvas, { radius: reach, from: arm + step * 50, to: arm + step * 50 + 85, thickness: 3.4, dryness });
  }
  const rng = random(35);
  for (let i = 0; i < 13; i++) {
    const angle = (i / 13) * TAU + step * 0.55 + rng.next() * 0.4;
    const r = Math.min(20, (7 + rng.next() * 12) * [0.7, 1, 1.12, 1.2][step]);
    if (step === 3 && i % 3 === 0) continue;
    const shape = PETALS[(i + step) % PETALS.length];
    canvas.blit(shape, Math.round(23.5 + Math.cos(angle) * r - shape.width / 2), Math.round(23.5 + Math.sin(angle) * r + step - shape.height / 2));
  }
  return canvas;
});

/** 오른쪽으로 날아가는 초승달 검기. 큰 원에서 왼쪽으로 비낀 원을 도려낸 모양이라 볼록한 쪽이 앞이다. */
const crescentMoon = (reach, belly, dryness, [edge, face, back]) => {
  const canvas = new Canvas(32, 48);
  const rng = random(52);
  const bristles = Array.from({ length: 48 }, () => rng.next());
  const [cx, cy] = [30 - reach, 23.5];
  const hollow = (reach * reach + (reach - belly) ** 2) / (2 * (reach - belly));
  return eachPixel(canvas, (x, y) => {
    const outer = reach - Math.hypot(x - cx, y - cy);
    const inner = Math.hypot(x - (cx + reach - belly - hollow), y - cy) - hollow;
    if (outer < 0 || inner < 0 || bristles[Math.floor(outer * 2)] < dryness) return;
    const t = outer / (outer + inner + 0.01);
    canvas.set(x, y, t < 0.42 ? edge : t < 0.74 ? face : back);
  });
};
const MOONLIGHT = ['paper3', 'gold3', 'gold2'];
const moon = [
  crescentMoon(16, 7, 0, MOONLIGHT),
  crescentMoon(23.5, 12, 0, MOONLIGHT),
  crescentMoon(23.5, 9, 0.4, ['paper3', 'gold3', 'blue4']),
];

const PUFF = [[1.1, 'stone1'], [0.9, 'stone3', 0.2], [0.55, 'paper1', 0.7]];
/** 왼쪽으로 달려 나간 뒤에 남는 바람과 흙먼지. 오른쪽이 출발한 곳이다. */
const dash = [
  puffs(speedLines(new Canvas(48, 16), 0, [[3, 14, 28], [7, 4, 40], [11, 10, 30]], 'paper3'), [[42, 12, 3], [37, 13, 2]], PUFF),
  puffs(
    speedLines(speedLines(new Canvas(48, 16), 0, [[3, 6, 22], [7, 0, 30], [11, 4, 20]], 'paper3'), 0, [[4, 12, 22], [8, 8, 26]], 'blue4'),
    [[43, 11, 3.6], [36, 12, 2.8], [29, 13, 2]],
    PUFF,
  ),
  puffs(speedLines(new Canvas(48, 16), 0, [[3, 4, 8], [7, 0, 10], [11, 6, 6]], 'blue4'), [[44, 9, 2.4], [37, 10, 2], [30, 12, 1.4], [23, 13, 1]], PUFF),
];

const RISE = outlinedSprite(
  ['...l...', '..lmm..', '.lmmmd.', 'lmmmmdd', '..lmd..', '..lmd..', '..lmd..'],
  { l: 'gold3', m: 'gold2', d: 'gold1' },
  'wood0',
);
const SINK = outlinedSprite(
  ['..lmd..', '..lmd..', '..lmd..', 'llmmmdd', '.lmmmd.', '..mmd..', '...d...'],
  { l: 'paper3', m: 'plum3', d: 'plum2' },
  'plum0',
);
const SPARK = sprite(['.g.', 'gxg', '.g.'], { g: 'gold2', x: 'paper3' });
export const oval = (canvas, cy, spread, outer, inner, broken, cx = canvas.width / 2 - 0.5) =>
  eachPixel(canvas, (x, y) => {
    const d = Math.hypot((x - cx) / spread, (y - cy) / (spread * 0.34));
    if (d <= 1 && d > 0.72 && !(broken && (x >> 1) % 3 === 0)) canvas.set(x, y, d > 0.87 ? outer : inner);
  });
/** 몸 양옆으로 올라가는 금빛 화살표. 얼굴은 가리지 않는다. */
const buff = frames(4, (step) => {
  const canvas = oval(new Canvas(32, 32), 27, [8, 13, 15, 15][step], 'gold1', 'gold3', step === 3);
  const top = [20, 13, 6, 1][step];
  canvas.blit(RISE, 0, top).blit(RISE, 23, Math.max(0, top - 3));
  for (const [x, y] of [[[14, 25]], [[8, 9], [21, 6]], [[3, 1], [26, 0], [14, 0]], [[8, 3], [21, 1]]][step]) canvas.blit(SPARK, x, y);
  return canvas;
});
/** 몸 양옆으로 내려앉는 보랏빛 화살표. */
const debuff = frames(4, (step) => {
  const canvas = oval(new Canvas(32, 32), 27, [6, 10, 14, 15][step], 'plum1', 'plum2', step > 1);
  // 짓누르듯 내려오는 가는 줄.
  for (const [x, top, length] of [[9, 0, 7], [22, 2, 8], [15, 0, 3]]) {
    const y = top + step * 4;
    if (step < 3) canvas.line(x, y, x, y + length, 'plum1').line(x, y + length - 2, x, y + length, 'plum3');
  }
  const top = [0, 6, 13, 19][step];
  canvas.blit(SINK, 0, top).blit(SINK, 23, top + 3);
  return canvas;
});

/** 몸을 감싼 비치는 구슬막. 0으로 생기고 1, 2를 번갈아 쓴다. */
const bubble = (radius, glint) => {
  const canvas = new Canvas(32, 32);
  return eachPixel(canvas, (x, y) => {
    const [dx, dy] = [x - 15.5, y - 15.5];
    const r = Math.hypot(dx, dy);
    if (r > radius) return;
    const angle = Math.atan2(dy, dx) / DEG;
    const shine = Math.abs(angle - glint) < 26;
    const color =
      r > radius - 1 ? 'blue2'
      : r > radius - 2.2 ? (dx + dy < 0 ? 'paper3' : 'blue4')
      : r > radius - 4.4 && shine ? 'paper3'
      : r > radius - 4 ? 'frostVeil'
      : null;
    paint(canvas, x, y, color);
  });
};
const shield = [bubble(10, -135), bubble(15.4, -135), bubble(15.4, -115)];

const ANGER = outlinedSprite(['..r..r..', '..r..r..', 'rrR..Rrr', '........', '........', 'rrd..drr', '..r..r..', '..r..r..'], { r: 'red2', R: 'red3', d: 'red1' }, 'ink');
/** 고함. 양옆으로 퍼지는 붉은 울림과 머리 위의 성난 표시. */
const taunt = frames(4, (step) => {
  const canvas = new Canvas(48, 48);
  const waves = [[10], [12, 18], [17, 23], [23]][step];
  for (const radius of waves) {
    const colors = radius > 20 ? ['red1', 'red1', 'red2'] : ['red2', 'red3', 'red3'];
    for (const side of [0, 180]) brush(canvas, { radius: radius + 0.5, from: side - 42, to: side + 42, thickness: 3.2, dryness: step === 3 ? 0.4 : 0, colors });
  }
  if (step < 3) canvas.blit(ANGER, 19, [4, 1, 2][step]);
  return canvas;
});

const DIZZY = outlinedSprite(['..y..', 'yyxyy', '.yyy.', '.y.y.'], { y: 'gold2', x: 'gold3' }, 'ink');
const DIZZY_FAR = outlinedSprite(['.y.', 'yxy', '.y.'], { y: 'gold1', x: 'gold2' }, 'ink');
/** 머리 위를 도는 별 셋. 세 장을 되풀이한다. */
const stun = frames(3, (step) => {
  const canvas = new Canvas(28, 14);
  const stars = [0, 1, 2].map((i) => {
    const angle = ((i + step / 3) / 3) * TAU;
    return [13.5 + Math.cos(angle) * 10, 6.5 + Math.sin(angle) * 3.4, Math.sin(angle)];
  });
  for (const [x, y, depth] of stars.sort((a, b) => a[2] - b[2])) {
    const shape = depth < -0.2 ? DIZZY_FAR : DIZZY;
    canvas.blit(shape, Math.round(x - shape.width / 2), Math.round(y - shape.height / 2));
  }
  return canvas;
});

const DEW = [
  outlinedSprite(['.m.', '.m.', 'mwn', 'mnn', '.n.'], { m: 'blue4', w: 'paper3', n: 'blue3' }, 'blue1'),
  outlinedSprite(['.m.', 'mwn', '.n.'], { m: 'blue4', w: 'paper3', n: 'blue3' }, 'blue1'),
];
/** 발밑 물결에서 떠올라 몸으로 모이는 푸른 물방울. */
const mana = frames(4, (step) => {
  const canvas = oval(new Canvas(32, 32), 27, [15, 12, 8, 4][step], 'blue2', 'blue4', false);
  const drops = [[3, 23, 1], [26, 21, 1], [9, 26, 0], [21, 27, 0], [6, 15, 0], [25, 12, 0]];
  drops.forEach(([x, y, small], i) => {
    const t = (step + 0.6 + (i % 3) * 0.25) / 4;
    if (t > 1 || (step === 0 && i > 3)) return;
    const shape = DEW[small];
    canvas.blit(shape, Math.round(x + (15.5 - x) * t * 0.8 - shape.width / 2), Math.round(y - 20 * t - shape.height / 2 + 3));
  });
  return canvas;
});

const FEATHER = outlinedSprite(['...xx', '..xxw', '.xxw.', '.xw..', 'j....'], { x: 'paper3', w: 'blue5', j: 'jade3' }, 'jade1');
const LOTUS = outlinedSprite(
  ['.....t.....', '....txt....', 't..ttxtt..t', 'tt.txxxt.tt', '.ttxtxtxtt.', '..tttttttt.', '...JJJJJ...'],
  { t: 'rose', x: 'paper3', J: 'jade2' },
  'red1',
);
/** 연꽃이 피며 솟는 빛기둥. 기준점은 아래 가운데. */
const revive = frames(5, (step) => {
  const canvas = new Canvas(32, 48);
  const height = [6, 26, 42, 40, 0][step];
  const half = [6, 8, 9, 5, 0][step];
  for (let y = 0; y < height; y++) {
    for (let x = -half; x < half; x++) {
      if ((x * 7 + 70) % 5 === 0 && y > height * 0.6) continue;
      canvas.set(16 + x, 42 - y, Math.abs(x + 0.5) < half * 0.45 ? 'mist' : 'jadeVeil');
    }
  }
  oval(canvas, 42.5, [7, 12, 15, 15, 15][step], 'jade2', 'jade3', step === 4);
  if (step < 4) canvas.blit(LOTUS, 10, 37);
  const plumes = [[], [[4, 24], [22, 28]], [[2, 12], [24, 16], [18, 4]], [[4, 5], [23, 8], [10, 20]], [[6, 16], [21, 22]]][step];
  plumes.forEach(([x, y], i) => canvas.blit((i + step) % 2 ? FEATHER : FEATHER.flipX(), x, y));
  return canvas;
});

const QUAKE = 80;
/** 다섯 칸을 울리는 내려치기. 보스의 slam과 같은 붓이지만 붉은 기운이 없다. */
const quake = [
  puffs(fissures(new Canvas(QUAKE, QUAKE), 0.6, ['ink', 'wood1'], 23), at(40, 40, [[0, 0, 9], ...ring(8, 9, 4, 24)]), [[1.1, 'gold1'], [0.9, 'gold3'], [0.55, 'paper3']]),
  debris(puffs(fissures(new Canvas(QUAKE, QUAKE), 0.9, ['ink', 'wood1'], 23), dust(24, 6, 40, 25, 40), DUST), 25, 26),
  debris(puffs(fissures(new Canvas(QUAKE, QUAKE), 1, ['ink', 'wood1'], 23), dust(35, 5, 52, 27, 40), DUST), 34, 28),
  puffs(fissures(new Canvas(QUAKE, QUAKE), 1, ['ink2', 'wood0'], 23), dust(37, 2.6, 34, 29, 40), DUST.slice(0, 3)),
];

/** 기준점이 아래 가운데인 이펙트. 나머지는 가운데. */
export const GROUNDED = new Set(['thunder', 'stone', 'revive']);

export const skillEffects = {
  arc,
  line,
  line_tip: lineTip,
  whirl: whirlOf(80),
  whirl_small: whirlOf(48),
  whirl_large: whirlOf(112),
  thrust,
  fist,
  arrow,
  bolt_fire: boltFire,
  bolt_ice: boltIce,
  bolt_orb: boltOrb,
  thunder,
  meteor,
  stone,
  rain,
  poison,
  blood,
  petals,
  moon,
  dash,
  quake,
  buff,
  debuff,
  shield,
  taunt,
  stun,
  mana,
  revive,
};
