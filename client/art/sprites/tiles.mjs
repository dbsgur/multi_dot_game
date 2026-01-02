import { Canvas, sprite } from '../lib/canvas.mjs';
import { random } from '../lib/random.mjs';

const SIZE = 16;

/**
 * 무늬를 겹치지 않게 흩뿌린다. 무늬가 칸 밖으로 잘리지 않고 바탕이 한 가지 색이라
 * 어떤 변형끼리 붙여도 이음새가 보이지 않는다.
 */
function scatter(canvas, seed, stamps) {
  const rng = random(seed);
  const taken = new Canvas(SIZE, SIZE);
  for (const [stamp, count] of stamps) {
    for (let n = 0; n < count; n++) {
      for (let attempt = 0; attempt < 40; attempt++) {
        const x = rng.int(0, SIZE - stamp.width);
        const y = rng.int(0, SIZE - stamp.height);
        let free = true;
        for (let j = -1; j <= stamp.height && free; j++) {
          for (let i = -1; i <= stamp.width; i++) if (taken.get(x + i, y + j)) free = false;
        }
        if (!free) continue;
        canvas.blit(stamp, x, y);
        taken.rect(x, y, stamp.width, stamp.height, 'ink');
        break;
      }
    }
  }
  return canvas;
}

const GRASS = { d: 'leaf2', l: 'leaf4' };
const tuft = sprite(['..l.', 'l.ld', 'dld.', '.d..'], GRASS);
const sprout = sprite(['.l', 'l.', 'dd'], GRASS);
const blades = sprite(['l.l', 'd.d'], GRASS);
const shortBlade = sprite(['l', 'd'], GRASS);
const grassDip = sprite(['.dd', 'dd.'], GRASS);

const grass = (seed, counts) =>
  scatter(new Canvas(SIZE, SIZE, 'leaf3'), seed, [
    [tuft, counts[0]],
    [sprout, counts[1]],
    [blades, counts[2]],
    [shortBlade, counts[3]],
    [grassDip, counts[4]],
  ]);

// 빽빽한 칸과 거의 빈 칸을 섞어야 넓은 들판이 고른 점무늬로 보이지 않는다.
const grassTiles = [
  grass(11, [0, 1, 1, 2, 1]),
  grass(29, [1, 1, 1, 3, 1]),
  grass(37, [0, 0, 0, 2, 1]),
  grass(64, [1, 2, 0, 1, 0]),
];

const blossom = (petal, heart) => sprite(['.p.', 'php', '.pd', '.d.'], { p: petal, h: heart, d: 'leaf2' });
const bud = (petal) => sprite(['p', 'd'], { p: petal, d: 'leaf2' });
const flowers = (seed, petals, counts) =>
  scatter(new Canvas(SIZE, SIZE, 'leaf3'), seed, [
    [blossom(petals[0], 'gold2'), counts[0]],
    [blossom(petals[1], 'gold1'), counts[1]],
    [bud(petals[0]), 2],
    [bud(petals[1]), 1],
    [tuft, 1],
    [blades, 1],
    [grassDip, 1],
  ]);

const flowerTiles = [
  flowers(5, ['rose', 'paper3'], [1, 1]),
  flowers(18, ['paper3', 'rose'], [1, 0]),
  flowers(31, ['rose', 'plum3'], [1, 0]),
  flowers(47, ['plum3', 'paper3'], [1, 1]),
];

const PATH = { d: 'wood3', l: 'wood5', s: 'stone2', t: 'stone3' };
const pathTiles = [71, 82, 93, 105].map((seed, i) =>
  scatter(new Canvas(SIZE, SIZE, 'wood4'), seed, [
    [sprite(['.dd', 'dd.'], PATH), 1 + (i % 2)],
    [sprite(['ll'], PATH), 2],
    [sprite(['d'], PATH), 3],
    [sprite(['ts', 'dd'], PATH), i % 3 === 0 ? 1 : 0],
    [sprite(['l', 'd'], PATH), 2],
  ]),
);

/** 어긋나게 깐 박석. 가로 이음매 위치가 모든 변형에서 같아 옆 칸과 이어진다. */
function plaza(accent) {
  const canvas = new Canvas(SIZE, SIZE, 'stone3');
  for (const [top, joints] of [[0, [3, 11]], [8, [7, 15]]]) {
    canvas.rect(0, top + 7, SIZE, 1, 'stone1');
    canvas.rect(0, top, SIZE, 1, 'paper1');
    canvas.rect(0, top + 6, SIZE, 1, 'stone2');
    for (const x of joints) {
      canvas.rect(x, top, 1, 7, 'stone1');
      canvas.rect((x + 15) % SIZE, top + 1, 1, 6, 'stone2');
    }
  }
  return accent(canvas);
}

const plazaTiles = [
  plaza((c) => c.set(5, 3, 'stone2').set(6, 3, 'stone2').set(10, 11, 'paper1')),
  plaza((c) => c.rect(4, 1, 5, 1, 'paper1').set(4, 2, 'paper1').set(7, 4, 'stone2').set(2, 12, 'stone2')),
  plaza((c) => c.line(9, 9, 11, 13, 'stone2').set(12, 11, 'stone2').set(4, 7, 'leaf2').set(5, 7, 'leaf3')),
  plaza((c) => c.set(13, 7, 'leaf2').set(11, 5, 'leaf2').set(11, 6, 'leaf2').set(5, 11, 'stone2')),
];

const WATER = { l: 'blue3', h: 'blue4', d: 'blue1', g: 'rose' };
const waterTiles = [134, 151, 168].map((seed, i) =>
  scatter(new Canvas(SIZE, SIZE, 'blue2'), seed, [
    [sprite(['..lhll..', 'll....ll'], WATER), 1],
    [sprite(['.dddddd', 'ddd....'], WATER), 1],
    [sprite(['dddd.', '...dd'], WATER), 1],
    [sprite(['llll'], WATER), 1],
    [sprite(['lh'], WATER), 1],
    [sprite(['gg'], WATER), i === 1 ? 1 : 0],
  ]),
);

const DRY = { d: 'straw1', l: 'straw3', p: 'wood5' };
const dryGrassTiles = [201, 214, 228, 239].map((seed, i) =>
  scatter(new Canvas(SIZE, SIZE, 'straw2'), seed, [
    [sprite(['p..', 'l.p', 'dl.', 'dd.'], DRY), i % 2],
    [sprite(['l..l', '.l.l', 'dd.d'], DRY), 1],
    [sprite(['l.l', 'd.d'], DRY), 2],
    [sprite(['l', 'd'], DRY), 2],
    [sprite(['.dd', 'dd.'], DRY), 1],
  ]),
);

const DIRT = { d: 'wood1', l: 'wood3', s: 'stone1', t: 'stone2' };
const dirtTiles = [301, 312, 325, 337].map((seed, i) =>
  scatter(new Canvas(SIZE, SIZE, 'wood2'), seed, [
    [sprite(['.dd', 'dd.'], DIRT), 1],
    [sprite(['ll.', '.dd'], DIRT), 1 + (i % 2)],
    [sprite(['ts', 'dd'], DIRT), i % 2],
    [sprite(['d'], DIRT), 2],
    [sprite(['l'], DIRT), 3],
  ]),
);

const ASH = { d: 'ink3', l: 'stone2', e: 'red2', h: 'gold2' };
const ashTiles = [401, 415, 427, 438].map((seed, i) =>
  scatter(new Canvas(SIZE, SIZE, 'stone1'), seed, [
    [sprite(['.ll.', 'l..d'], ASH), 1],
    [sprite(['.dd', 'dd.'], ASH), 1],
    [sprite(['ll'], ASH), 2],
    [sprite(['d'], ASH), 3],
    [sprite(['l'], ASH), 2],
    [sprite(['e'], ASH), i === 2 ? 1 : 0],
  ]),
);

/** 금은 모든 변형에서 같은 네 지점으로 드나들어 옆 칸의 금과 이어진다. */
function cracked(routes, glow = []) {
  const canvas = new Canvas(SIZE, SIZE, 'stone1');
  const crack = new Canvas(SIZE, SIZE);
  for (const route of routes) {
    for (let i = 1; i < route.length; i++) crack.line(...route[i - 1], ...route[i], 'ink2');
  }
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) if (crack.get(x, y - 1) && !crack.get(x, y)) canvas.set(x, y, 'stone2');
  }
  canvas.blit(crack);
  for (const [x, y, color] of glow) canvas.set(x, y, color);
  return canvas;
}

const crackedTiles = [
  cracked([[[0, 5], [3, 9], [7, 10], [10, 6], [15, 5]], [[10, 0], [9, 3], [10, 6]], [[7, 10], [10, 15]]]),
  cracked([[[0, 5], [4, 2], [8, 4], [9, 9], [10, 15]], [[10, 0], [8, 4]], [[9, 9], [13, 8], [15, 5]]]),
  cracked(
    [[[0, 5], [2, 9], [6, 13], [10, 15]], [[10, 0], [12, 3], [15, 5]], [[12, 3], [7, 6], [2, 9]]],
    [[3, 10, 'red2'], [4, 11, 'gold1'], [5, 12, 'red2'], [4, 12, 'red1'], [5, 13, 'red1']],
  ),
  cracked([[[0, 5], [5, 6], [6, 11], [10, 15]], [[10, 0], [13, 2], [15, 5]]]),
];

/** 이무기를 모시던 제단 바닥. 박석과 같은 짜임에 주사로 그린 문양과 불씨가 남아 있다. */
function altar(paint) {
  const canvas = new Canvas(SIZE, SIZE, 'ink3');
  for (const [top, joints] of [[0, [3, 11]], [8, [7, 15]]]) {
    canvas.rect(0, top, SIZE, 1, 'stone1');
    canvas.rect(0, top + 7, SIZE, 1, 'ink');
    for (const x of joints) {
      canvas.rect(x, top, 1, 7, 'ink');
      canvas.rect((x + 1) % SIZE, top + 1, 1, 6, 'stone1');
    }
  }
  return paint(canvas);
}

const altarTiles = [
  altar((c) => c.set(6, 4, 'ink2').set(7, 4, 'ink2').set(12, 12, 'ink2')),
  altar((c) =>
    c.line(4, 6, 6, 3, 'ink').line(6, 3, 9, 2, 'ink').set(5, 5, 'red2').set(6, 4, 'gold1').set(7, 3, 'red2').set(4, 7, 'red1'),
  ),
  altar((c) =>
    c.map(['.r.rr.', 'r.....', 'r.RR.r', '.....r', '.rr.r.'], { r: 'red1', R: 'red2' }, 9, 10),
  ),
  altar((c) => c.line(9, 10, 12, 13, 'ink2').set(13, 13, 'ink2').set(1, 4, 'stone1').set(5, 2, 'ink2')),
];

const BRIDGE = { h: 'wood4', m: 'wood3', d: 'wood2', k: 'wood0', n: 'ink3' };
const bridgeTiles = [
  sprite(
    [
      'hhhhhhhhhhhhhhhh',
      'mnmmmmmdmmmmmmnm',
      'mmmdddmmmmmmmmmm',
      'dddddddddddddddd',
      'kkkkkkkkkkkkkkkk',
      'hhhhhhhhhhhhhhhh',
      'mnmmmmmmmmmmmmnm',
      'mmmmmmmmdddmmmmm',
      'mmmmmmmmmmmmmmmm',
      'dddddddddddddddd',
      'kkkkkkkkkkkkkkkk',
      'hhhhhhhhhhhhhhhh',
      'mnmmddmmmmmmmmnm',
      'mmmmmmmmmmmddmmm',
      'dddddddddddddddd',
      'kkkkkkkkkkkkkkkk',
    ],
    BRIDGE,
  ),
  sprite(
    [
      'hhhhhhhhhhhhhhhh',
      'mnmmmmmmmmmmmmnm',
      'mmmmmmmmmddddmmm',
      'dddddddddddddddd',
      'kkkkkkkkkkkkkkkk',
      'hhhhhhkkhhhhhhhh',
      'mnmmmdkmmmmmmmnm',
      'mmmmmmdmmmmmmmmm',
      'mmdddmmmmmmmdmmm',
      'dddddddddddddddd',
      'kkkkkkkkkkkkkkkk',
      'hhhhhhhhhhhhhhhh',
      'mnmmmmmmmddmmmnm',
      'mmmmmmmmmmmmmmmm',
      'dddddddddddddddd',
      'kkkkkkkkkkkkkkkk',
    ],
    BRIDGE,
  ),
];

const WALL_TONES = [
  { face: 'stone2', light: 'stone3', dark: 'stone1' },
  { face: 'stone2', light: 'paper1', dark: 'stone1' },
  { face: 'stone1', light: 'stone2', dark: 'ink3' },
];

/** 막돌로 쌓은 돌담. [시작 칸, 너비, 색]이 한 덩이이고 오른쪽을 넘으면 왼쪽으로 이어진다. */
function wall(courses, moss) {
  const canvas = new Canvas(SIZE, SIZE, 'ink2');
  let top = 0;
  for (const { height, stones } of courses) {
    for (const [start, width, toneIndex] of stones) {
      const tone = WALL_TONES[toneIndex];
      const [w, h] = [width - 1, height - 1];
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const corner = (x === 0 || x === w - 1) && (y === 0 || y === h - 1);
          if (corner && w > 3) continue;
          const color = y === 0 || (x === 0 && y < h - 1) ? tone.light : y === h - 1 || x === w - 1 ? tone.dark : tone.face;
          canvas.set((start + x) % SIZE, top + y, color);
        }
      }
    }
    top += height;
  }
  for (const [x, y] of moss) canvas.set(x, y, 'leaf2').set(x + 1, y, 'leaf3');
  return canvas;
}

const wallTiles = [
  wall(
    [
      { height: 5, stones: [[13, 7, 0], [4, 5, 1], [9, 4, 2]] },
      { height: 6, stones: [[1, 8, 1], [9, 8, 0]] },
      { height: 5, stones: [[14, 5, 2], [3, 6, 0], [9, 5, 0]] },
    ],
    [],
  ),
  wall(
    [
      { height: 5, stones: [[13, 7, 0], [4, 9, 0]] },
      { height: 6, stones: [[1, 5, 0], [6, 3, 2], [9, 8, 0]] },
      { height: 5, stones: [[14, 5, 2], [3, 4, 1], [7, 7, 0]] },
    ],
    [[6, 4], [10, 10]],
  ),
  wall(
    [
      { height: 5, stones: [[13, 7, 0], [4, 4, 2], [8, 5, 0]] },
      { height: 6, stones: [[1, 4, 2], [5, 4, 0], [9, 8, 0]] },
      { height: 5, stones: [[14, 5, 2], [3, 11, 1]] },
    ],
    [[2, 15]],
  ),
];

/**
 * 짚을 엮은 초가지붕. 네 줄마다 짚단 끝의 그늘이 지고, 새끼줄이 마름모로 얽힌다.
 * 모든 무늬가 16칸마다 반복되어 집 크기와 상관없이 이어진다.
 */
function thatch() {
  const canvas = new Canvas(SIZE, SIZE, 'straw2');
  const rng = random(19);
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const row = y % 4;
      const roll = rng.next();
      if (row === 3 && roll < 0.72) canvas.set(x, y, 'straw1');
      else if (row === 0 && roll < 0.5) canvas.set(x, y, 'straw3');
      else if (roll < 0.12) canvas.set(x, y, 'straw1');
      else if (roll > 0.86) canvas.set(x, y, 'straw3');
    }
  }
  for (let i = 0; i < SIZE; i++) {
    canvas.set(i, i, 'wood1').set(i, SIZE - 1 - i, 'wood1');
    canvas.set((i + 1) % SIZE, i, 'straw3').set((i + 1) % SIZE, SIZE - 1 - i, 'straw3');
  }
  return canvas;
}

const ROCK = { d: 'ink3', m: 'stone1', l: 'stone2', h: 'stone3', w: 'paper1', g: 'leaf2', G: 'leaf4' };
const rock = sprite(
  [
    '................',
    '................',
    '.....hhhh.......',
    '...hhwwhhl......',
    '..hhwhhhlllm....',
    '..hhhhhllllmm...',
    '.hhhhhlllllmmm..',
    '.hhhlllldlllmm..',
    '.hhllllmdllmmmm.',
    '.lllllmmmdlmmmd.',
    '.lGgllmmmdmmmmd.',
    '.GggGllmmmmmmdd.',
    '.gggGgmmmmmmddd.',
    '..mggmmmmmmddd..',
    '....mmmmddddd...',
    '................',
  ],
  ROCK,
).outline('ink2');

export const rocks = [
  rock,
  sprite(
    [
      '................',
      '................',
      '................',
      '.........hhh....',
      '.......hhwhll...',
      '......hhwhhllm..',
      '......hhhhllmm..',
      '..hhh.hhhllmmmm.',
      '.hwhlllhlllmdmm.',
      '.hhllmdlllmmdmd.',
      '.hllmmdlllmmmmd.',
      '.lllmmdgllmmmdd.',
      '.lGmmmdGgmmmddd.',
      '..ggmddgmmmddd..',
      '................',
      '................',
    ],
    ROCK,
  ).outline('ink2'),
];

const FENCE = { h: 'wood4', m: 'wood3', d: 'wood2', k: 'wood0' };
const fence = sprite(
  [
    '......khhk......',
    '......kmdk......',
    'kkkkkkkhmkkkkkkk',
    'hhhhhhkhdkhhhhhh',
    'mmmmmmkhdkmmmmmm',
    'kkkkkkkhmkkkkkkk',
    '......khdk......',
    'kkkkkkkhmkkkkkkk',
    'hhhhhhkhdkhhhhhh',
    'mmmmmmkhdkmmmmmm',
    'kkkkkkkhmkkkkkkk',
    '......khdk......',
    '......khdk......',
    '......kmdk......',
    '......kkkk......',
  ],
  FENCE,
);

const MAT = { h: 'wood5', m: 'wood4', d: 'wood3', k: 'wood1' };
const mat = sprite(
  [
    'khhhhhhhhhhhhk',
    'kmdmdmdmdmdmdk',
    'khhhhhhhhhhhhk',
    'kmdmdmdmdmdmdk',
    'khhhhhhhhhhhhk',
    'kmdmdmdmdmdmdk',
    'khhhhhhhhhhhhk',
    'kmdmdmdmdmdmdk',
    'kkkkkkkkkkkkkk',
  ],
  MAT,
);

const over = (base, paint) => paint(new Canvas(SIZE, SIZE).blit(base));
const withTrunk = (base, trunk) =>
  over(base, (c) => {
    c.darkenEllipse(8.5, 11, 7.5, 4.5);
    c.map(['.kddk.', '.kmdk.', 'kmmddk'], trunk, 5, 11);
    return c;
  });

export const tiles = {
  grass: grassTiles,
  flowers: flowerTiles,
  path: pathTiles,
  plaza: plazaTiles,
  water: waterTiles,
  tree: grassTiles.slice(0, 2).map((base) => withTrunk(base, { k: 'wood0', d: 'wood1', m: 'wood2' })),
  rock: rocks.map((stone, i) => over(grassTiles[i], (c) => c.darkenEllipse(8.5, 12.5, 7.5, 3).blit(stone))),
  wall: wallTiles,
  house: [thatch()],
  dry_grass: dryGrassTiles,
  dirt: dirtTiles,
  dead_tree: dryGrassTiles.slice(0, 2).map((base) => withTrunk(base, { k: 'ink2', d: 'ink3', m: 'stone1' })),
  ash: ashTiles,
  cracked: crackedTiles,
  dark_tree: ashTiles.slice(0, 2).map((base) => withTrunk(base, { k: 'ink', d: 'ink2', m: 'ink3' })),
  altar: altarTiles,
  bridge: bridgeTiles,
  shop_npc: [over(plazaTiles[0], (c) => c.blit(mat, 1, 6))],
  smith_npc: [over(plazaTiles[2], (c) => c.blit(mat, 1, 6))],
  fence: [over(grassTiles[1], (c) => c.darkenEllipse(7.5, 13, 8, 2).blit(fence, 0, 0))],
};
