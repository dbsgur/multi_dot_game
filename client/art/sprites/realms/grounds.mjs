import { Canvas, sprite } from '../../lib/canvas.mjs';
import { random } from '../../lib/random.mjs';

const SIZE = 16;
const wrap = (n) => ((n % SIZE) + SIZE) % SIZE;

/** 무늬를 서로 닿지 않게 흩뿌린다. 칸 밖으로 잘리는 무늬가 없어 어떤 변형끼리 붙여도 이어진다. */
function scatter(canvas, seed, stamps, gap = 1) {
  const rng = random(seed);
  const taken = new Canvas(SIZE, SIZE);
  for (const [stamp, count] of stamps) {
    for (let n = 0; n < count; n++) {
      for (let attempt = 0; attempt < 60; attempt++) {
        const x = rng.int(0, SIZE - stamp.width);
        const y = rng.int(0, SIZE - stamp.height);
        let free = true;
        for (let j = -gap; j < stamp.height + gap && free; j++) {
          for (let i = -gap; i < stamp.width + gap; i++) if (taken.get(x + i, y + j)) free = false;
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

const plain = (color) => new Canvas(SIZE, SIZE, color);
const strewn = (base, seeds, stampsOf) => seeds.map((seed, i) => scatter(plain(base), seed, stampsOf(i)));

// ── 동양 ──────────────────────────────────────────────

const MOSS = { l: 'leaf3', L: 'leaf4', d: 'leaf1' };
const cushion = sprite(['..lll..', '.lLllll', 'lllllld', '.ddddd.'], MOSS);
const smallCushion = sprite(['.ll.', 'lLld', '.dd.'], MOSS);
const mossBit = sprite(['ll', '.d'], MOSS);
const mossDip = sprite(['.ddd', 'dd..'], MOSS);
const moss = strewn('leaf2', [3, 18, 27, 46], (i) => [
  [cushion, [1, 0, 1, 0][i]],
  [smallCushion, [1, 2, 0, 1][i]],
  [mossDip, 1],
  [mossBit, [1, 2, 2, 1][i]],
  [sprite(['l'], MOSS), 2],
]);

// 떨어져 마른 댓잎. 가운데가 통통하고 끝이 뾰족한 잎이 네 방향으로 눕는다.
const leafOn = (rows, light, dark) => sprite(rows, { l: light, d: dark });
const BLADES = [
  ['.....l', '..lll.', 'llld..', '.d....'],
  ['l.....', '.lll..', '..llld', '....d.'],
  ['..lll..', 'llllldd'],
  ['..l', '.ll', '.ld', 'l..'],
];
const bambooLitter = strewn('leaf4', [5, 14, 33, 41], (i) => [
  [leafOn(BLADES[[0, 2, 1, 3][i]], 'wood5', 'leaf3'), 1],
  [leafOn(BLADES[[1, 0, 3, 2][i]], 'straw3', 'leaf3'), 1],
  [leafOn(BLADES[[2, 3, 0, 1][i]], 'leaf5', 'leaf3'), 1 + (i % 2)],
  [leafOn(['.dd', 'dd.'], 'leaf3', 'leaf3'), 1],
]);

/** 비질 자국이 남은 다진 마당. 빗자루가 부챗살처럼 쓸고 간 결이 칸마다 방향을 바꾼다. */
function sweptYard([cx, cy, from], pebbles) {
  const canvas = plain('paper1');
  for (let y = 1; y < SIZE - 1; y++) {
    for (let x = 1; x < SIZE - 1; x++) {
      const r = Math.hypot(x - cx, y - cy) - from;
      if (r < 0 || r > 9.5) continue;
      if (Math.floor(r) % 3 === 0) canvas.set(x, y, 'wood5');
    }
  }
  for (const [x, y] of pebbles) canvas.set(x, y, 'stone3').set(x + 1, y, 'stone3').set(x + 1, y + 1, 'wood4');
  return canvas;
}
const templeYard = [
  sweptYard([-3, 18, 6], [[11, 12]]),
  sweptYard([19, 17, 5], []),
  sweptYard([-2, -4, 7], [[12, 3], [3, 12]]),
  sweptYard([8, 24, 11], []),
];

/**
 * 갈라진 판이 맞물린 바닥. 가장자리에 걸치는 판(rim)은 모든 변형이 같고 안쪽 판(inner)만 바뀌어 옆 칸과 이어진다.
 * 칸마다 가장 가까운 판의 번호와, 이웃 판까지 남은 거리를 낸다.
 */
function plates(rim, inner, reach = (dx, dy) => Math.hypot(dx, dy * 1.15)) {
  const points = [
    ...rim.flatMap(([px, py], id) => [-SIZE, 0, SIZE].flatMap((dx) => [-SIZE, 0, SIZE].map((dy) => [px + dx, py + dy, id]))),
    ...inner.map(([px, py], i) => [px, py, rim.length + i]),
  ];
  return (x, y) => {
    let [first, second, id] = [Infinity, Infinity, 0];
    for (const [px, py, plate] of points) {
      const d = reach(x - px, y - py);
      if (d < first) [first, second, id] = [d, plate === id ? second : first, plate];
      else if (d < second && plate !== id) second = d;
    }
    return { id, gap: second - first };
  };
}

/** 판을 칠하고 오른쪽 아래에 금을, 위에 밝은 줄을 넣는다. toneOf는 판 번호에서 색을 고른다. */
function slabFloor(plateAt, toneOf, detail = []) {
  const canvas = new Canvas(SIZE, SIZE);
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const { id } = plateAt(x, y);
      const { face, light, dark } = toneOf(id);
      const split = plateAt(x + 1, y).id !== id || plateAt(x, y + 1).id !== id;
      canvas.set(x, y, split ? dark : plateAt(x, y - 1).id !== id ? light : face);
    }
  }
  for (const [x, y, color] of detail) canvas.set(x, y, color);
  return canvas;
}

// 푸른빛이 도는 바위산. 넓은 면은 돌빛이고 판이 어긋나 솟은 턱의 앞면과 박힌 돌에만 푸른빛이 돈다.
// 금은 네 변의 같은 자리(옆은 y 7, 위아래는 x 11)로만 드나들어, 어떤 변형끼리 붙여도 판의 모서리가 이어진다.
const BLUE_CRAG = { H: 'blue4', h: 'blue3', d: 'blue2', s: 'stone1' };
const blueCrag = [
  [
    '...........d....',
    '..........hd....',
    '..........hd....',
    '..........hds...',
    '........hhdds...',
    '..hhhhhhdddds...',
    '.hdddddddddss...',
    'dddddddddsss...d',
    '.sssssssss..hhd.',
    '............dd..',
    '............ds..',
    '...hh......hd...',
    '..hd.......ds...',
    '...........d....',
    '...........d....',
    '...........d....',
  ],
  [
    '...........d....',
    '...........d....',
    '..........d.....',
    '................',
    '................',
    '....hhhhhhh.....',
    '.hhhdddddddh....',
    'dddddddddddd...d',
    '.ddddddsssdds.d.',
    '..sssss....s..d.',
    '................',
    '................',
    '...HHh..........',
    '...hhhd.....d...',
    '....dds....d....',
    '...........d....',
  ],
  [
    '...........d....',
    '...........d....',
    '..........d.....',
    '................',
    '....hh..........',
    '...hd...........',
    '...........hhhh.',
    'd.........hddddd',
    '.dd......hdddds.',
    '..s......hddss..',
    '.........hds....',
    '.........hds....',
    '...hh....hdds...',
    '..hd......hds...',
    '..........hd....',
    '...........d....',
  ],
  [
    '...........d....',
    '....HHHHh...d...',
    '...Hhhhhhh......',
    '..Hhhhhhhdd.....',
    '..hhhhhhddds....',
    '..dddddddddss...',
    '...dddddddss....',
    'd....sssss.....d',
    '.d...........dd.',
    '............d...',
    '................',
    '................',
    '................',
    '...s............',
    '..s........d....',
    '...........d....',
  ],
].map((rows) => plain('stone2').map(rows, BLUE_CRAG));

// ── 서양 ──────────────────────────────────────────────

/** 이랑을 따라 선 밀. 이삭이 엇갈려 서서 넓게 깔아도 밭으로 보인다. */
function wheatField(seed) {
  const canvas = plain('straw3');
  const rng = random(seed);
  const legend = { g: 'wood5', G: 'gold3', d: 'straw2', k: 'straw1' };
  const ears = [
    sprite(['.G..', 'Ggd.', 'Ggd.', '.gd.', '.d..', '.dd.', '.d..'], legend),
    sprite(['..g.', '.Ggd', 'Ggd.', '.gd.', '.d..', 'dd..', '.d..'], legend),
    sprite(['.g..', 'ggd.', 'ggd.', '.gd.', '.d..', '.dk.', '.k..'], legend),
  ];
  for (const [row, top] of [0, 8].entries()) {
    for (let i = 0; i < 3; i++) {
      const x = i * 5 + (row ? 2 : 0);
      if (rng.next() < 0.3) canvas.rect(x + 1, top + 4, 1, 2, 'straw2').set(x + 3, top + 5, 'straw2');
      else canvas.blit(rng.pick(ears), Math.min(12, x + rng.int(0, 1)), top + rng.int(0, 1));
    }
  }
  return canvas;
}
const wheat = [4, 17, 25, 38].map(wheatField);

/** 크기가 다른 판돌을 두 줄로 어긋나게 깐 성의 바닥. 이음매는 모든 변형이 같다. */
const FLAGS = [[3, 0, 8, 8], [12, 0, 6, 8], [8, 9, 8, 6], [1, 9, 6, 6]];
function flagstones(sunk, wear) {
  const canvas = plain('stone1');
  FLAGS.forEach(([left, top, w, h], i) => {
    for (let x = 0; x < w; x++) {
      canvas.rect(wrap(left + x), top, 1, h, 'stone2');
      if (i === sunk) canvas.set(wrap(left + x), top, 'ink3').set(wrap(left + x), top + h - 1, 'stone3');
      else if (x > 0 && x < w - 2) canvas.set(wrap(left + x), top, 'stone3');
      canvas.set(wrap(left + x), top + h, 'ink3');
    }
  });
  return wear(canvas);
}
const castleFloor = [
  flagstones(-1, (c) => c.line(5, 5, 7, 3, 'stone1').set(8, 3, 'stone1')),
  flagstones(3, (c) => c.set(10, 12, 'stone1').set(11, 12, 'stone1')),
  flagstones(0, (c) => c.set(4, 12, 'stone3').set(5, 12, 'stone3')),
  flagstones(-1, (c) => c.set(7, 9, 'leaf2').set(7, 10, 'leaf3').set(7, 11, 'leaf2').set(6, 8, 'leaf2').set(12, 12, 'stone1')),
];

// 붉은 갈색 바위산. 낮은 턱이 층층이 지고 모난 돌이 박혀 있다. 턱은 양옆의 같은 줄로 드나들어 칸을 넘어 이어진다.
const CRAG = { H: 'wood4', h: 'wood3', d: 'wood1' };
const crag = [
  [
    '...........d....',
    '..........hd....',
    '.........hdd....',
    '....hhhhhdd.....',
    '...hddddd.......',
    '...hdd..........',
    'hhhdd...........',
    'dddd............',
    '................',
    '.........HHH....',
    '........Hhhhd...',
    '........hhhd....',
    '.........dd.....',
    '...d............',
    '....dd..........',
    '................',
  ],
  [
    '...........d....',
    '...........d....',
    '............d...',
    '.HH..........d..',
    'Hhhd............',
    '.dd.............',
    '.............hhh',
    '............hddd',
    '..........hhdd..',
    '.........hddd...',
    '.......hhdd.....',
    '......hddd......',
    '.....hdd........',
    '.....dd.....HH..',
    '...........Hhhd.',
    '............dd..',
  ],
  [
    '................',
    '................',
    '.........d......',
    '........d.......',
    '........d.......',
    '................',
    'hhhh........hhhh',
    'dddhh.....hhdddd',
    '.dddhhhhhhddddd.',
    '...ddddddddd....',
    '....ddddd.......',
    '................',
    '....HHHHH.......',
    '...Hhhhhd.......',
    '...hhhhhd.......',
    '....dddd........',
  ],
  [
    '................',
    '....HHHH........',
    '...Hhhhd........',
    '...Hhhhdd.......',
    '...hhhhd........',
    '....ddd.........',
    '................',
    '................',
    '..........dd....',
    '............dd..',
    '..............d.',
    '................',
    '..d......HH.....',
    '...d......d.....',
    '...d............',
    '................',
  ],
].map((rows) => plain('wood2').map(rows, CRAG));

// ── 천국 ──────────────────────────────────────────────

// 뭉게뭉게 부푼 구름의 등. 둥근 혹이 이어진 흰 덩이마다 아랫볼에 옅은 그늘이 진다.
const PUFF = { w: 'paper3', b: 'blue4' };
const cloud = strewn('blue5', [3, 9, 21, 36], (i) => [
  [sprite(['....www.....', '..wwwwwwww..', '.wwwwwwwwwww', 'wwwwwwwwwwww', 'wwwwwbwwwwwb', 'bwwwb.bwwwb.', '.bbb...bbb..'], PUFF), [1, 0, 1, 0][i]],
  [sprite(['..www...', '.wwwwww.', 'wwwwwwww', 'wwwbwwwb', 'bwwbbwb.', '.bb..b..'], PUFF), [0, 1, 0, 2][i]],
  [sprite(['.www.', 'wwwww', 'bwwwb', '.bbb.'], PUFF), [1, 1, 0, 0][i]],
  [sprite(['www', 'bbb'], PUFF), [1, 1, 2, 0][i]],
]);

/** 넓은 흰 대리석. 판이 만나는 모서리마다 금 못이 박혀 있다. */
function marbleSlab(veins) {
  const canvas = plain('paper3').rect(0, 15, SIZE, 1, 'paper1').rect(15, 0, 1, SIZE, 'paper1');
  for (const [color, ...points] of veins) {
    for (let i = 1; i < points.length; i++) canvas.line(...points[i - 1], ...points[i], color);
  }
  return canvas.set(15, 15, 'gold1').set(14, 15, 'gold2').set(15, 14, 'gold2').set(0, 15, 'gold2').set(15, 0, 'gold2');
}
const marble = [
  marbleSlab([['paper2', [1, 12], [4, 9], [5, 6], [9, 2]], ['blue5', [2, 12], [5, 9], [6, 6], [9, 3]]]),
  marbleSlab([['paper2', [6, 13], [9, 10], [13, 8]]]),
  marbleSlab([['paper2', [2, 5], [6, 3], [8, 1]], ['paper2', [8, 12], [11, 11], [13, 8]], ['blue5', [8, 13], [11, 12], [13, 9]]]),
  marbleSlab([]),
];

// 구름 사이로 뚫린 하늘. 물로 보이지 않게 가로줄 없이 비워 두고, 까마득한 아래로 뭉게구름이 드물게 지나간다.
const SKY = { w: 'blue5', W: 'paper3', b: 'blue3' };
const FAR_CLOUD = [
  '.....WWW........',
  '....WWWww.......',
  '.WW.Wwwwwww.....',
  'WWwwwwwwwwwww...',
  'Wwwwwwwwwwwwww..',
  '.wwwww.wwwwwww..',
  '..www...www.w...',
  '...........w....',
];
const FAR_PUFF = ['..WW...', '.WWwww.', 'wwwwwww', '.ww..w.'];
const sky = (...stamps) => stamps.reduce((canvas, [rows, x, y]) => canvas.map(rows, SKY, x, y), plain('blue4'));
const skyHole = [
  sky([['w'], 11, 4]),
  sky([['w'], 3, 11], [['w'], 12, 7]),
  sky([FAR_CLOUD, 1, 4]),
  sky([FAR_PUFF, 8, 9], [['w'], 3, 3]),
];
/** 위쪽 칸이 구멍이 아닐 때 까는 하늘. 딛고 선 바닥의 두께가 드러나 아래가 뚫린 것으로 보인다. */
const skyHoleEdge = [
  ['bbbbbbbbbbbbbbbb', 'bbbbbb.bbbbbbbbb', '.bbbb...bbbbbb.b', '..bb......bb....'],
  ['bbbbbbbbbbbbbbbb', 'bbb.bbbbbbb.bbbb', 'bb...bbbbb...bbb', '......bbb.......'],
  ['bbbbbbbbbbbbbbbb', 'bbbbbbbb.bbbbbbb', '.bbbbbb...bbbb.b', '...bb......b....'],
].map((rows) => plain('blue4').rect(0, 0, SIZE, 6, 'blue3').map(rows, SKY, 0, 6));

// ── 극락 ──────────────────────────────────────────────

/** 금 벽돌을 삿자리처럼 어긋나게 짰다. 짜임이 16칸마다 되풀이된다. */
function goldBricks(glints) {
  const canvas = plain('gold3');
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const kind = ((((x >> 2) - (y >> 2)) % 4) + 4) % 4;
      if ((y % 4 === 3 && kind !== 3) || (x % 4 === 3 && kind !== 0)) canvas.set(x, y, 'gold2');
    }
  }
  for (const [x, y, color] of glints) canvas.set(x, y, color);
  return canvas;
}
const goldBrick = [
  goldBricks([[1, 1, 'paper3'], [2, 1, 'paper3']]),
  goldBricks([[9, 9, 'paper3'], [9, 10, 'paper3']]),
  goldBricks([[13, 5, 'paper3']]),
  goldBricks([[5, 13, 'paper3'], [6, 13, 'paper3']]),
];

const JADE = { l: 'jade3', d: 'jade1', g: 'gold2', G: 'gold3', w: 'paper3', r: 'rose' };
const jadeGrass = strewn('jade2', [12, 23, 34, 45], (i) => [
  [sprite(['..l.', 'l.ld', 'dld.', '.d..'], JADE), [1, 0, 1, 0][i]],
  [sprite(['.g.', 'gGg', '.d.'], JADE), [1, 0, 0, 1][i]],
  [sprite(['l.l', 'd.d'], JADE), [1, 2, 1, 1][i]],
  [sprite(['.l', 'l.', 'dd'], JADE), [0, 1, 1, 0][i]],
  [sprite(['l', 'd'], JADE), 2],
  [sprite(['.dd', 'dd.'], JADE), 1],
]);

const POND = { p: 'jade2', P: 'jade3', r: 'rose', w: 'paper3', y: 'gold2', d: 'jade2', k: 'leaf0' };
const PAD = sprite(['.PPPP..', 'Ppppp..', 'pppp.pp', '.pppppk', '..kkkk.'], POND);
const SMALL_PAD = sprite(['.PP.', 'Pp.p', '.ppk'], POND);
const RIPPLE = sprite(['dddd'], POND);
const LOTUS = sprite(['....w....', '..w.w.w..', '.rwwwwwr.', 'rrwryrwrr', '.rrrrrrr.', 'kpppppppk'], POND);
const LOTUS_BUD = sprite(['.w.', 'rwr', 'rrr', '.p.'], POND);
const at = (stamps) => stamps.reduce((c, [stamp, x, y]) => c.blit(stamp, x, y), plain('jade1'));
const lotusPond = [
  at([[LOTUS, 3, 6], [SMALL_PAD, 10, 1], [RIPPLE, 2, 3], [RIPPLE, 8, 14]]),
  at([[PAD, 7, 1], [SMALL_PAD, 1, 9], [RIPPLE, 9, 11], [RIPPLE, 1, 4]]),
  at([[PAD, 1, 4], [LOTUS_BUD, 10, 5], [SMALL_PAD, 9, 11], [RIPPLE, 3, 13]]),
];

// ── 서양지옥 ───────────────────────────────────────────

const HEX_CENTRES = [[0, 0], [16, 0], [0, 8], [16, 8], [0, 16], [16, 16], [8, 4], [8, 12], [8, -4], [8, 20]];
/** 육각 돌기둥 가운데 어느 것에 드는지. 기둥 자리가 16칸마다 되풀이된다. */
function hexAt(x, y) {
  let best = [Infinity, 0];
  HEX_CENTRES.forEach(([cx, cy], i) => {
    const [dx, dy] = [Math.abs(x + 0.5 - cx), Math.abs(y + 0.5 - cy)];
    const distance = Math.max(dy, dy * 0.5 + dx * 0.75);
    if (distance < best[0]) best = [distance, i];
  });
  return HEX_CENTRES[best[1]];
}
const sameHex = (a, b) => wrap(a[0] - b[0]) === 0 && a[1] === b[1] && a[0] === b[0];

function columns(paint) {
  const canvas = plain('ink3');
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const here = hexAt(x, y);
      const edge = !sameHex(here, hexAt(x + 1, y)) || !sameHex(here, hexAt(x, y + 1));
      const lit = !sameHex(here, hexAt(x - 1, y)) || !sameHex(here, hexAt(x, y - 1));
      if (edge) canvas.set(x, y, 'ink2');
      else if (lit) canvas.set(x, y, 'stone1');
    }
  }
  paint(canvas);
  return canvas;
}
const basalt = [
  columns((c) => c.set(6, 4, 'ink2').set(7, 4, 'ink2').set(9, 12, 'stone1')),
  columns((c) => c.set(8, 11, 'ink2').set(9, 12, 'ink2').set(10, 3, 'stone1')),
  columns((c) => c.set(7, 13, 'stone1').set(8, 13, 'stone1').set(6, 3, 'ink2')),
  columns((c) => c.set(9, 5, 'ink2').set(6, 11, 'ink2')),
];

/** 기둥 사이로 용암빛이 새는 검은 바위. 빛은 칸 안쪽 틈에만 들어 이음새와 상관없다. */
function glowing(seed, reach) {
  return columns((canvas) => {
    const rng = random(seed);
    const [gx, gy] = [rng.int(5, 10), rng.int(5, 10)];
    const glow = new Canvas(SIZE, SIZE);
    for (let y = 1; y < SIZE - 1; y++) {
      for (let x = 1; x < SIZE - 1; x++) {
        const here = hexAt(x, y);
        if (sameHex(here, hexAt(x + 1, y)) && sameHex(here, hexAt(x, y + 1))) continue;
        const far = Math.hypot(x - gx, y - gy);
        if (far < reach) glow.set(x, y, far < reach * 0.4 ? 'gold1' : far < reach * 0.75 ? 'red2' : 'red1');
      }
    }
    for (let y = 1; y < SIZE - 1; y++) {
      for (let x = 1; x < SIZE - 1; x++) if (glow.get(x, y - 1) && !glow.get(x, y)) canvas.set(x, y, 'red0');
    }
    canvas.blit(glow);
  });
}
const crackedBasalt = [glowing(4, 7), glowing(9, 5), glowing(15, 7.5), glowing(22, 4)];

/** 끓는 용암. 식은 껍질 사이로 밝은 물길이 그물처럼 이어진다. */
const LAVA_RIM = [[1, 4], [12, 1], [6, 13]];
const lava = [[[12, 8]], [[9, 6]], []].map((inner, i) => {
  const plateAt = plates(LAVA_RIM, inner);
  const canvas = plain('red2');
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const { id, gap } = plateAt(x, y);
      const crust = id >= LAVA_RIM.length ? 'red0' : 'red1';
      canvas.set(x, y, gap < 1.4 ? 'red3' : gap < 5 ? 'red2' : crust);
    }
  }
  // 가장 뜨거운 곳은 칸 안쪽 물길에만 둔다.
  for (let y = 2; y < SIZE - 2; y++) {
    for (let x = 2; x < SIZE - 2; x++) if (plateAt(x, y).gap < 0.8 && (x * 3 + y + i) % 7 < 5) canvas.set(x, y, 'gold2');
  }
  return canvas;
});

// ── 동양지옥 ───────────────────────────────────────────

const SOIL = { d: 'plum0', l: 'red1', s: 'ink3', t: 'stone1' };
const soilStamps = (i) => [
  [sprite(['.dd', 'dd.'], SOIL), 1],
  [sprite(['ll.', '.dd'], SOIL), 1 + (i % 2)],
  [sprite(['ts', 'dd'], SOIL), i % 2],
  [sprite(['d'], SOIL), 2],
  [sprite(['ll'], SOIL), 1],
];
const bloodSoil = strewn('red0', [6, 19, 28, 43], soilStamps);

const LILY = { r: 'red2', R: 'red3', d: 'red1', g: 'leaf2', k: 'plum0' };
const LILIES = [
  sprite(['R.......R', '.d.r.r.d.', '..drrrd..', '.rrrRrrr.', 'r..rrr..r', '.d..g..d.', '....g....', '....g....', '...kgk...'], LILY),
  sprite(['R.r.R', '.rrr.', 'rrRrr', '.dgd.', '..g..', '.kgk.'], LILY),
];
const spiderLily = [
  [[LILIES[0], 0, 1], [LILIES[1], 10, 8]],
  [[LILIES[1], 4, 9]],
  [[LILIES[0], 6, 6]],
  [[LILIES[1], 9, 1], [LILIES[1], 2, 6]],
].map((stamps, i) => {
  const canvas = scatter(plain('red0'), 50 + i, [[sprite(['d'], SOIL), 3], [sprite(['ll'], SOIL), 1]]);
  for (const [stamp, x, y] of stamps) canvas.blit(stamp, x, y);
  return canvas;
});

const STYX = { l: 'plum1', h: 'plum2', d: 'ink', r: 'red1' };
const blackRiver = [134, 151, 168].map((seed, i) =>
  scatter(plain('ink2'), seed, [
    [sprite(['...llhll..', '.lll...lll', 'l.........'], STYX), 1],
    [sprite(['.ddddddd', 'ddd.....'], STYX), 1],
    [sprite(['dddd.', '...dd'], STYX), 1],
    [sprite(['llll'], STYX), 1],
    [sprite(['rr'], STYX), i === 1 ? 1 : 0],
  ]),
);

// ── 우주 ──────────────────────────────────────────────

const DUST = { k: 'plum0', s: 'plum2', S: 'plum3', w: 'paper3' };
const stardust = strewn('plum1', [2, 14, 28, 41], (i) => [
  [sprite(['..kkk..', '.kkkkk.', 'ksssssk', '.sssss.'], DUST), i === 0 ? 1 : 0],
  [sprite(['.kk.', 'ksss', '.ss.'], DUST), i === 2 ? 1 : 0],
  [sprite(['.S.', 'SwS', '.S.'], DUST), i === 1 ? 1 : 0],
  [sprite(['s.s', '.s.'], DUST), 2],
  [sprite(['ss'], DUST), 1],
  [sprite(['S'], DUST), 2],
  [sprite(['kk'], DUST), 2],
]);

/** 소용돌이치다 굳은 땅. 결은 칸 안에서 끝나고, 도는 자리와 방향이 변형마다 다르다. */
function warpedGround([cx, cy, turn, reach], ripples) {
  const canvas = plain('plum0');
  for (let t = 0.6; t < reach; t += 0.05) {
    const angle = t * turn + cx;
    if (Math.floor(t * 2.1) % 5 === 4) continue;
    const [x, y] = [Math.round(cx + Math.cos(angle) * t * 1.08), Math.round(cy + Math.sin(angle) * t * 0.92)];
    if (x > 0 && y > 0 && x < 15 && y < 15) canvas.set(x, y, t < reach * 0.3 ? 'plum2' : 'plum1');
  }
  for (const [x0, y, length, bend] of ripples) {
    for (let i = 0; i < length; i++) {
      const at = Math.round(y + bend * Math.sin((i / (length - 1)) * Math.PI));
      canvas.set(x0 + i, at, 'plum1');
      if (i > 1 && i < length - 2) canvas.set(x0 + i, at + 1, 'ink2');
    }
  }
  return canvas;
}
const warped = [
  warpedGround([7, 8, 1.15, 6.6], [[10, 13, 5, 1], [1, 1, 5, 1]]),
  warpedGround([0, 0, 1, 0], [[2, 3, 9, 2], [5, 8, 10, -2], [1, 12, 8, 1.5], [12, 2, 3, 0]]),
  warpedGround([10, 6, -1.4, 4.6], [[1, 11, 9, 2], [1, 3, 4, -1], [11, 13, 4, -1]]),
  warpedGround([0, 0, 1, 0], [[5, 3, 10, -2], [1, 7, 7, 2], [9, 10, 6, 1.5], [2, 13, 7, -1]]),
];

/** 가라앉은 돌집의 바닥. 큰 판돌이 저마다 비스듬히 기울어 반듯한 모서리가 하나도 없고, 옥빛 물때가 끼었다. */
const SUNKEN = { face: 'leaf1', light: 'leaf2', dark: 'leaf0' };
const SUNKEN_RIM = [[2, 4], [13, 12]];
const askew = (dx, dy) => Math.max(Math.abs(dx * 0.94 + dy * 0.34), Math.abs(dy * 1.05 - dx * 0.22));
const sunkenStone = [
  [[[9, 7]], [[8, 6, 'jade1'], [9, 6, 'jade1'], [10, 7, 'jade1'], [9, 8, 'jade1'], [8, 8, 'jade1'], [7, 7, 'jade1']]],
  [[], [[5, 11, 'leaf0'], [6, 11, 'leaf0'], [7, 12, 'leaf0']]],
  [[[7, 10]], [[4, 4, 'leaf2'], [5, 4, 'leaf2'], [11, 4, 'leaf0'], [12, 5, 'leaf0']]],
  [[[10, 6]], [[12, 12, 'jade1'], [13, 12, 'jade1'], [12, 13, 'jade1'], [3, 5, 'jade1'], [4, 5, 'jade1']]],
].map(([inner, detail]) => slabFloor(plates(SUNKEN_RIM, inner, askew), () => SUNKEN, detail));

const STARS = { s: 'blue2', w: 'paper3', p: 'plum2', b: 'blue3', n: 'plum1' };
const voids = [1, 13, 27, 40].map((seed, i) =>
  scatter(plain('ink'), seed, [
    [sprite(['..s..', '..b..', 'sbwbs', '..b..', '..s..'], STARS), i === 0 ? 1 : 0],
    [sprite(['.p.', 'pwp', '.p.'], STARS), i === 1 ? 1 : 0],
    [sprite(['w'], STARS), [1, 2, 0, 1][i]],
    [sprite(['b'], STARS), [1, 1, 1, 2][i]],
    [sprite(['s'], STARS), [2, 1, 2, 3][i]],
    [sprite(['p'], STARS), [1, 2, 1, 2][i]],
    [sprite(['n'], STARS), 3],
  ]),
);

export const grounds = {
  moss,
  bamboo_litter: bambooLitter,
  temple_yard: templeYard,
  blue_crag: blueCrag,
  wheat,
  castle_floor: castleFloor,
  crag,
  cloud,
  marble,
  sky_hole: skyHole,
  sky_hole_edge: skyHoleEdge,
  gold_brick: goldBrick,
  jade_grass: jadeGrass,
  lotus_pond: lotusPond,
  basalt,
  cracked_basalt: crackedBasalt,
  lava,
  blood_soil: bloodSoil,
  spider_lily: spiderLily,
  black_river: blackRiver,
  stardust,
  warped,
  sunken_stone: sunkenStone,
  void: voids,
};
