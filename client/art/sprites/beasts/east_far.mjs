import { Canvas, sprite } from '../../lib/canvas.mjs';
import { lambert, tone } from '../../lib/shading.mjs';

/** 한 칸 넓힌 자리에 조각들을 뒤에서 앞 순서로 놓고 먹선을 두른다. */
function assemble(width, height, ...parts) {
  const canvas = new Canvas(width, height);
  for (const [part, dx, dy] of parts) canvas.blit(part, dx, dy);
  return canvas.outline('ink');
}

/** 조각 하나에 먹선을 두른다. 겹친 조각이 서로 묻히지 않는다. */
const outlined = (part) => new Canvas(part.width + 2, part.height + 2).blit(part, 1, 1).outline('ink');

const rad = (deg) => (deg * Math.PI) / 180;

/** 세 점씩 이어지는 곡선을 잘게 나눈다. 점마다 [x, y, 굵기, 깊이]. */
function trace(knots, step = 0.02) {
  const points = [];
  for (let i = 0; i + 3 < knots.length; i += 3) {
    for (let t = 0; t < 1; t += step) {
      const u = 1 - t;
      const weights = [u ** 3, 3 * u * u * t, 3 * u * t * t, t ** 3];
      points.push([0, 1, 2, 3].map((axis) => weights.reduce((sum, w, k) => sum + w * (knots[i + k][axis] ?? 0), 0)));
    }
  }
  return points;
}

/** 곡선을 따라 공을 굴려 뱀 같은 몸통을 만든다. paint는 칸마다 색을 고른다. */
function tube(width, height, points, paint, gap = 3) {
  const hits = new Array(width * height);
  let along = 0;
  points.forEach(([cx, cy, radius, depth], i) => {
    const [bx, by] = points[Math.max(0, i - 1)];
    const [ax, ay] = points[Math.min(points.length - 1, i + 1)];
    const length = Math.hypot(ax - bx, ay - by) || 1;
    const [tx, ty] = [(ax - bx) / length, (ay - by) / length];
    along += Math.hypot(cx - bx, cy - by);
    for (let y = Math.max(0, Math.floor(cy - radius)); y <= Math.min(height - 1, cy + radius); y++) {
      for (let x = Math.max(0, Math.floor(cx - radius)); x <= Math.min(width - 1, cx + radius); x++) {
        const [dx, dy] = [x - cx, y - cy];
        const inside = radius * radius - dx * dx - dy * dy;
        if (inside < 0) continue;
        const near = depth + Math.sqrt(inside);
        const at = y * width + x;
        if (hits[at]?.near >= near) continue;
        hits[at] = { near, along, radius, across: (tx * dy - ty * dx) / radius, nx: dx / radius, ny: dy / radius };
      }
    }
  });
  const canvas = new Canvas(width, height);
  hits.forEach((hit, at) => {
    const [x, y] = [at % width, Math.floor(at / width)];
    const covered = [[1, 0], [-1, 0], [0, 1], [0, -1]].some(
      ([ox, oy]) => canvas.inside(x + ox, y + oy) && hits[(y + oy) * width + x + ox]?.near - hit.near > gap,
    );
    canvas.set(x, y, covered ? 'ink' : paint(hit));
  });
  return canvas;
}

/** 등을 따라 솟은 지느러미. */
function fins(canvas, points, { from, to, every, height, colors }) {
  for (let i = from; i < to; i += every) {
    const [[x0, y0, radius], [x1, y1]] = [points[i], points[i + 1]];
    const length = Math.hypot(x1 - x0, y1 - y0) || 1;
    const [tx, ty] = [(x1 - x0) / length, (y1 - y0) / length];
    for (let h = 0; h <= height; h += 0.5) {
      const half = (height - h) * 0.5 + 0.2;
      for (let w = -half; w <= half; w += 0.5) {
        const [px, py] = [x0 + ty * (radius - 1 + h) + tx * (w + h * 0.7), y0 - tx * (radius - 1 + h) + ty * (w + h * 0.7)];
        canvas.set(Math.round(px), Math.round(py), colors[Math.min(colors.length - 1, Math.floor((h / (height + 0.1)) * colors.length))]);
      }
    }
  }
  return canvas;
}

/** 한 칸 굵기로 휘는 선. 깃대와 수염에 쓴다. */
function curve(canvas, points, colors) {
  const [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = points;
  for (let t = 0; t <= 1; t += 0.02) {
    const u = 1 - t;
    const at = (a, b, c, d) => Math.round(u ** 3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t ** 3 * d);
    canvas.set(at(x0, x1, x2, x3), at(y0, y1, y2, y3), colors[Math.min(colors.length - 1, Math.floor(t * colors.length))]);
  }
  return canvas;
}

// 강철이: 용이 되지 못하고 탄 이무기. 비늘 틈이 벌겋고 뿔 하나는 부러져 불씨가 남았다.
const CHARRED = {
  s: 'stone2', S: 'stone1', K: 'ink3', d: 'ink2', k: 'ink', R: 'red2', r: 'red1', o: 'gold1', y: 'gold3', Y: 'gold2',
  t: 'paper3',
};
const charred = (rows) => sprite(rows, CHARRED);
const gangHead = charred([
  '................sS..',
  '..............sSSd..',
  '...........Y.sSSd...',
  '..........oRsSSd....',
  '..sss.....dSSSd.....',
  '.sSSSSs.sssSSdK.....',
  'sSKdKSSSSkkkKSKKd...',
  'SKRKKSKKkkyykSKKKd..',
  'SKKKKKKKkyYkkKKKKdd.',
  'KKKKKKKKKkkKKKKKKKdd',
  'ktKKtKtkkkKKKRKKKd..',
  '.k.tRtRRrkkKKKRKKKdd',
  '..RyYYoRRrkKKRKKKd..',
  '.tkRtRRtrrkKRKKdd...',
  '.SSktkktkkKKKKd.....',
  '..KKKKKKKKKKdd......',
  '...dddddddd.........',
]);
const gangSkin = ({ along, across, nx, ny, radius }) => {
  const light = lambert(nx * 0.95, ny * 0.95);
  if (radius > 1.4 && Math.floor(along) % 4 === 0 && across > -0.15) return across > 0.72 ? 'red1' : across > 0.2 ? 'gold1' : 'red2';
  return tone(['ink', 'ink2', 'ink2', 'ink3', 'ink3', 'stone1'], 0.34 + light * 0.62);
};
const gangcheori = [0, 1].map((n) => {
  const [w, h] = [40, 32];
  const points = trace([
    [14, 13, 3, 6], [20, 15 + n, 3, 5], [19, 5.6 + n, 3, 5], [27, 5.6 + n, 3.2, 5],
    [33.4, 5.6 + n, 3.3, 5], [36.4, 15, 3.4, 5], [29, 18.2, 3.4, 5],
    [20, 20.8, 3.4, 5], [8, 19.6, 3.4, 5], [11.5, 26, 3.2, 5],
    [14, 29.3, 2.9, 5], [22, 27.7, 2.9, 5], [28, 27.6, 2.5, 5],
    [35, 27.4, 2, 5], [38, 25, 1.4, 5], [35 + n, 19, 0.6, 5],
  ]);
  const back = fins(new Canvas(w, h), points, { from: 26, to: 92, every: 8, height: 2.6, colors: ['ink2', 'ink3', 'ink3', 'red2'] });
  return assemble(w, h, [back, 0, 0], [tube(w, h, points, gangSkin), 0, 0], [outlined(gangHead), 0, n]);
});

// 불가사리: 곰 몸에 코끼리 코와 소 꼬리. 온몸이 쇠 바늘이고 부러진 칼을 물었다.
const IRON = {
  K: 'ink3', S: 'stone1', s: 'stone2', L: 'stone3', d: 'ink2', k: 'ink', y: 'gold3', o: 'gold1', r: 'red1',
  R: 'red2', G: 'gold2', t: 'paper3', p: 'paper1', b: 'blue3', B: 'blue5', w: 'paper3', h: 'wood2', H: 'wood1',
  e: 'wood3', E: 'wood4',
};
const iron = (rows) => sprite(rows, IRON);
const trunkTips = [
  ['..LsS............', '.LSdSK....LsS....', '.Sd.dK...LSHHK...'],
  ['.LsS.............', 'LSdSK.....LsS....', 'Sd.dK....LSHHK...'],
];
const ironHead = trunkTips.map((tip) =>
  iron([
    ...tip,
    'LSd....LsSKHHKd..',
    'LKSd..LsSSSSSSSd.',
    'sSSd.LsSSSSSSSSSd',
    '.sKSssSSkkkkSSSSd',
    '.sSSSSSkkyyokSSKd',
    '..sKSSKSSkkkSKSSd',
    '...KSSSSSSSSSSKKd',
    '.....KKktktktSSKd',
    '.......krrrrrkSKd',
    '.......ktktktKKd.',
    '.......sSSKSKKd..',
    '........KKdKdd...',
  ]),
);
const ironBody = iron([
  '............KKKKK...........',
  '..........KKKKKKKKK.........',
  '.........KKKKKKKKKKKK.......',
  '........KKKKKKKKKKKKKKK.....',
  '........KKKKKKKKKKKKKKKK....',
  '........KKKKKKKKKKKKKKKKd...',
  '........KKKKKKKKKKKKKKKKdd..',
  '........KKKKKKKKKKKKKKKKdd..',
  '........KKKKKKKKKKKKKKKKdd..',
  '........KKKKKKKKKKKKKKKKdd..',
  '........dKKKKKKKKKKKKKKddd..',
  '........ddKKKKKKKKKKKKdddd..',
  '........ddddddddddddddddd...',
  '........dddddddddddddddd....',
]);
const ironLegs = [
  iron([
    '.LsSSSKd....dLsSSSSKKd.',
    '.sSSSSKKdddddsSSSSSSKKd',
    'LsSSSKSKKd..LsSSSSSKSKd',
    'sSSSSKdKKd...KsSSSSSKKd',
    'sSSKKKdKKd...KKsSSKKKKd',
    'sSSSSKdKKKd..KKsSSSSKKd',
    'tKtKtKdpKpK..pKtKtKtKK.',
  ]),
  iron([
    '.LsSSSKd....dLsSSSSKKd.',
    '..sSSSKKdddddsSSSSSSKKd',
    '..LsSSSKKd..LsSSSSSKSKd',
    '..sSSSKKKd..sSSSSSKKKKd',
    '..sSKKKKKd..sSSKKKd.KKd',
    '..sSSSSKKKd.sSSSSKd.KKd',
    '..tKtKtKpKp.tKtKtKdpKp.',
  ]),
];
/** 뒤로 누운 쇠 바늘 한 대. 밑동은 두 칸, 끝은 한 칸이다. */
function needle(canvas, x, y, angle, length) {
  const [dx, dy] = [Math.cos(angle), Math.sin(angle)];
  for (let t = 0; t <= length; t += 0.5) {
    const [px, py] = [Math.round(x + dx * t), Math.round(y + dy * t)];
    canvas.set(px, py, t > length - 1.5 ? 'paper3' : t > length * 0.4 ? 'blue4' : 'blue3');
    if (t < length - 1.5) canvas.set(px + 1, py + (dx > 0.8 ? 1 : 0), 'blue1');
  }
}
/** 등줄기에 선 긴 바늘과, 옆구리를 엇갈려 덮은 짧은 바늘. */
const quills = [
  [15, 19, -60, 3], [19, 19, -56, 3], [23, 19, -52, 3],
  [17, 16, -60, 3], [21, 16, -56, 3], [25, 17, -40, 4],
  [15, 13, -70, 3], [19, 13, -60, 3], [23, 13, -50, 3],
  [14, 9, -106, 5], [17, 8, -90, 6], [20, 9, -72, 6], [23, 11, -54, 6], [25, 13, -36, 6],
];
const cowTail = [
  iron(['KSSS..', '...SS.', '....S.', '....S.', '...eEh', '..eEeh', '..eEhH', '..eehH', '...hH.', '...H..']),
  iron(['KSSSS.', '....SS', '.....S', '....S.', '...eEh', '..eEeh', '.eEehH', '.eehH.', '..hH..', '..H...']),
];
const brokenSword = iron([
  '.......G......',
  'B.BBBBBG......',
  'wBwwwwwGhHhHhG',
  '.b.bbbbG....r.',
  '.......G....R.',
  '............R.',
]);
const bulgasari = [0, 1].map((n) => {
  const [w, h] = [32, 28];
  const canvas = new Canvas(w, h);
  const coat = new Canvas(w, h).blit(ironBody, 2, 6 + n);
  for (const [x, y, angle, length] of quills) needle(coat, x, y + n, rad(angle + n * 4), length);
  canvas.blit(outlined(cowTail[n]), 24, 14 + n);
  canvas.blit(outlined(coat), -1, -1);
  canvas.blit(outlined(ironLegs[n]), 4, 19);
  canvas.blit(outlined(ironHead[n]), 0, 4 + n);
  canvas.blit(outlined(brokenSword), 0, 13 + n);
  return canvas;
});

// 여기부터 사신 넷. 이마의 금빛 구슬(주작은 금빛 볏)과 소용돌이 바람 무늬로 한 벌이 된다.
const CLOUD = { W: 'paper3', c: 'blue5', C: 'blue4', D: 'blue3' };
const cloud = (rows) => sprite(rows, CLOUD);
/** 발치에 도는 바람. 가늘어서 먹선 없이 그린다. */
const swirl = cloud([
  '..WWW.....',
  '.W...W....',
  'W..W.W..WW',
  'W.WC.W.WC.',
  'CW..CWWC..',
  '.CWWCCC...',
]);

// 백호
const TIGER = {
  W: 'paper3', w: 'paper2', p: 'paper1', s: 'stone3', d: 'stone1', k: 'ink', i: 'ink3', B: 'blue4', b: 'blue2',
  n: 'rose', r: 'red1', R: 'red0', t: 'paper3', G: 'gold2', g: 'gold3',
};
const tiger = (rows) => sprite(rows, TIGER);
const tigerHead = tiger([
  '....WW...WWW.....',
  '...WiW..WiiiW....',
  '...WWWWWWWiiw....',
  '..WWkWkWWWWWWw...',
  '..WWWgGWkWWWkkp..',
  '.WWWWGGWWWWWWwp..',
  '.kkWWWWWWWkkkkkp.',
  '.bBkkWWkkkbBkwwp.',
  '.WkkWWWWkkkkWkkp.',
  'WWWWWWWWWWWWWwwps',
  'nnnWWWkWWkkkWkkps',
  'knkkWWWWWWWWkkwps',
  'kkkkkkkkWkkWwwps.',
  'tkRRRRRtkWWkkkps.',
  '.RrrrRRkWWWWwwps.',
  '.trrrRtkWkkkwps..',
  '..tWtWWWWwwwps...',
  '...wwwwwpppss....',
]);
const tigerTrunk = tiger([
  'WWWWWW.....WWWWw.',
  'WkkWWkkWWkkWWkkwp',
  'WWkkWWkkWWkkWWkkp',
  'kWWkkWWkkWWkkWWkp',
  'kkWWkWWWkWWWkWWwp',
  'wkWWkkWWkkWWkkWWp',
  'wkkWWkWWWkWWWkkkp',
  'wwkwwwwwwwwWWWWkp',
  'pwwwwpwwwwwWkkWwp',
  'sppppppppppWWkkwp',
]);
const tigerLegs = [
  tiger([
    '.............WWWwpsssssWWWWwp.',
    '............WkkWwp..ddsWWkkwp.',
    '............WWkkp....dd.WWWkwp',
    '...........WWWWp.....dd..kWWwp',
    '...........WkkWp....ddd..kkWwp',
    '..........WWWwp....ddd..WWWwp.',
    '..........WkWkw....kdd..WkWkw.',
  ]),
  tiger([
    '.............WWWwpsssssWWWWwp.',
    '.............WkkWpdddsWWkkwp..',
    '.............WWkkp.ddsWWWkps..',
    '.............WWWwp..dsWkWwpdd.',
    '.............kkWp...dWWkkp.dd.',
    '.............WWwp..ddWWwp..dd.',
    '............WkWkw..kWkWkw.kdd.',
  ]),
];
const tigerTail = [
  tiger([
    '..kkkWW..',
    '.kkkWWkk.',
    '.k...kkWW',
    '......WWw',
    '......kkk',
    '......WWw',
    '.....WWwp',
    '....kkkk.',
    '...WWWw..',
  ]),
  tiger([
    '.kkk.....',
    'kkkkWW...',
    'kk.kWWkk.',
    '.....kkWW',
    '......WWw',
    '......kkk',
    '.....WWwp',
    '....kkkk.',
    '...WWWw..',
  ]),
];
const whiteTiger = [0, 1].map((n) =>
  assemble(32, 26, [tigerTail[n], 22, 1 + n], [tigerLegs[n], 1, 18], [tigerTrunk, 13, 8 + n], [tigerHead, 1, 1 + n]).blit(swirl, n, 20),
);

// 주작
const BIRD = {
  o: 'red3', R: 'red2', r: 'red1', d: 'red0', k: 'ink', y: 'gold3', Y: 'gold2', g: 'gold1', w: 'paper3', j: 'jade2',
};
const bird = (rows) => sprite(rows, BIRD);
const birdBody = bird([
  '.....yy..........',
  '......yR..yy.....',
  '.......RR..yR....',
  '.....RRRRR..RR...',
  '....oRRRRRRRRr...',
  '...oRkkkRRRr.....',
  'yyYRRwkRRRr......',
  'yY.oRRRRRr.......',
  'Y...oRRr.........',
  '....oRRr.........',
  '...ooRRRr........',
  '...oyRRRRrr......',
  '...oyyRRRRrrrr...',
  '...ooyyRRRRrrrrr.',
  '....ooyyRRRrrrrrr',
  '.....oooRRrrrrrd.',
  '.......rrrrrddd..',
]);
const birdFeet = [
  bird(['..YY...Yg...', '..Yg..Yg....', 'YYYg.YYg....', 'Y..YgY..Y...', '...Y....Y...']),
  bird(['..YY...Yg...', '..Yg...Yg...', '.YYYg.YYg...', '.Y..YgY..Y..', '....Y....Y..']),
];
const nearWing = [
  bird([
    '.............ooo',
    '..........ooRRRy',
    '........ooRRRrYy',
    '......ooRRRrrd..',
    '.....oRRRooRRRy.',
    '....oRRrRRRRrYy.',
    '...oRRRrRRrrd...',
    '..oRRRrooRRRy...',
    '.oRRRrRRRRrYy...',
    '.oRRrRRRrrd.....',
    'oRRRrooRRy......',
    'oRRrRRRrYy......',
    'oRRrRRrd........',
    'oRRRRrr.........',
    '.rRRrr..........',
  ]),
  bird([
    '................',
    '................',
    '................',
    '......ooooooo...',
    '...oooRRRRRRRRy.',
    '..oRRRRrrRRRRrYy',
    '.oRRRrrRRRrrdd..',
    '.oRRrRRooRRRRy..',
    'oRRRrRRRRRRRrYy.',
    'oRRrRRRrrrrd....',
    'oRRrRRooRRRy....',
    '.oRRrRRRRRrYy...',
    'oRRRrRRrrd......',
    'oRRRRrrr........',
    '.rRRrr..........',
  ]),
];
const farWing = [
  bird(['....RRR', '...RRrY', '..RRrdR', '.RRrdRY', '.RrdRRr', 'RRrdRrY', 'RrdRRrd', 'RrdRrdY', 'RrdRrd.', '.rrdrd.']),
  bird(['.......', '..RRR..', '.RRrdY.', '.RrdRRY', 'RRrdRrd', 'RrdRRrY', 'RrdRrd.', 'RrdRrd.', '.rrdrd.', '.......']),
];
const plumeTip = bird(['...RRR', '.RYYYR', 'RYyyYR', 'RYjyYr', 'RYYYr.', '.rrr..']);
const vermilionBird = [0, 1].map((n) => {
  const canvas = new Canvas(32, 32);
  const plume = (points, tip, [x, y]) => {
    const layer = new Canvas(32, 32);
    curve(layer, points, ['red2', 'red2', 'red3']);
    curve(layer, points.map(([px, py]) => [px, py + 1]), ['red1']);
    canvas.blit(layer.blit(tip, x, y).outline('ink'));
  };
  plume([[12, 18], [12, 23], [13, 26], [17, 27 - n]], plumeTip.flipY(), [17, 25 - n]);
  plume([[15, 18], [18, 21], [20, 24], [24, 23]], plumeTip.flipY(), [24, 21]);
  plume([[17, 16], [20, 19], [24, 19], [26, 17 + n]], plumeTip, [25, 13 + n]);
  canvas.blit(outlined(farWing[n]), 13, n);
  canvas.blit(outlined(birdFeet[n]), 5, 20 - n);
  canvas.blit(outlined(birdBody), 0, 4 - n);
  canvas.blit(outlined(nearWing[n]), 13, 1 - n);
  return canvas.blit(swirl, n, 26);
});

// 현무
const TURTLE = {
  B: 'blue2', b: 'blue1', c: 'blue0', C: 'blue0', k: 'ink', y: 'gold3', G: 'gold2', g: 'gold3', p: 'paper1',
  P: 'paper2', s: 'stone3', L: 'blue3', a: 'gold1', h: 'wood2', j: 'jade2', J: 'jade3', n: 'jade1', r: 'red0',
  R: 'red2', w: 'paper3',
};
const turtle = (rows) => sprite(rows, TURTLE);
const turtleHead = turtle([
  '.....LLBBb..',
  '...LLBGgBBb.',
  '..LBBBGGBBb.',
  '.LBkkkkBBBbb',
  '.LBBkyykBBbb',
  '.PPBBkkBBBbb',
  'PPpBBBBBBbbc',
  'ppskkkkkBbbc',
  'sskBBBbkbbc.',
  '.k.bbbbbbcc.',
  '.....bbcbbcc',
  '.....bbbcbcc',
]);
const turtleLeg = turtle(['.Bbbbc', 'LBbbbc', 'LBbbcc', 'BBbbbc', 'BBbbbc', 'wBwbwc']);
const turtleLegFar = turtle(['cccC', 'cccC', 'cccC', 'cccC', 'scsC']);

/** 육각 등딱지. 판마다 왼쪽 위가 밝고 오른쪽 아래가 어두워 볼록해 보인다. */
function shell(width, height, [cx, cy, rx, ry], plates) {
  const canvas = new Canvas(width, height);
  const far = (x, y, [px, py]) => Math.hypot(x - px, (y - py) * 1.1);
  for (let y = Math.ceil(cy - ry); y <= cy; y++) {
    for (let x = Math.ceil(cx - rx); x <= cx + rx; x++) {
      const [nx, ny] = [(x - cx) / rx, (y - cy) / ry];
      if (nx * nx + ny * ny > 1) continue;
      const [first, second] = [...plates].sort((a, b) => far(x, y, a) - far(x, y, b));
      const tilt = -((x - first[0]) * 0.07 + (y - first[1]) * 0.12);
      const light = 0.42 + tilt - nx * 0.16 - ny * 0.05;
      const seam = far(x, y, second) - far(x, y, first) < 0.9;
      canvas.set(x, y, seam ? tone(['blue1', 'blue2', 'blue3'], 0.52 - nx * 0.35 - ny * 0.2) : tone(['ink2', 'ink2', 'blue0', 'blue0', 'blue1'], light));
    }
  }
  return canvas;
}

const snakeSkin = ({ along, across, nx, ny, radius }) => {
  const light = lambert(nx * 0.95, ny * 0.95);
  const mark = Math.floor(along / 2.5) % 2 && Math.abs(across) < 0.45;
  return mark ? 'jade1' : tone(['jade1', 'jade2', 'jade3'], 0.42 + light * 0.55);
};
const snakeHead = [
  turtle([
    '.....JJJj...',
    '..JJJJJjjjj.',
    'JJJJkkkjjjjn',
    'jjjjkykjjjnn',
    'kkwkkkjjjnn.',
    '..rrrkkjjnn.',
    'RR.rrrkjjn..',
    '..w.jjjjnn..',
    '.jjjjjjnn...',
    '..nnnnn.....',
  ]),
  turtle([
    '.....JJJj...',
    '..JJJJJjjjj.',
    'JJJJkkkjjjjn',
    'jjjjkykjjjnn',
    'kwkkkkjjjnn.',
    '.rrrrkkjjnn.',
    'RRRrrrkjjn..',
    '.jwjjjjjnn..',
    '..nnnnnnn...',
  ]),
];
const hexes = [[28, 16], [20, 16], [12, 16], [36, 16], [24, 9.5], [32, 9.5], [16, 9.5], [24, 22.5], [32, 22.5], [16, 22.5]];
const shellRim = turtle(['LBBkLBBkLBBkLBBkLBBkBBbkBbbkb', 'gGGGGGGGGGGGGGaaaaaaaaaaahhhh']);
const blackTortoise = [0, 1].map((n) => {
  const [w, h] = [40, 30];
  const canvas = new Canvas(w, h);
  const put = (part, x, y) => canvas.blit(outlined(part), x - 1, y - 1);
  const neck = tube(w, h, trace([[28, 14, 2.3, 1], [38, 14, 2.3, 1], [40, 3 + n, 2.3, 2], [30, 4 + n, 2.3, 3]]), snakeSkin);
  put(turtleLegFar, 15 + n, 23);
  put(turtleLegFar, 26 - n, 23);
  put(neck, 0, 0);
  put(turtleLeg, 10 - n, 23);
  put(turtleLeg, 29 + n, 23);
  put(shell(w, h, [23, 22, 14.6, 13.2], hexes), 0, 0);
  put(shellRim, 9, 22);
  put(tube(w, h, trace([[22 - n, 27, 0.7, 3], [27 - n, 28, 1.4, 3], [26, 23, 2, 3], [23, 19, 2, 3], [20, 14, 2, 3], [19, 13, 2, 3], [16, 10, 2, 3]]), snakeSkin), 0, 0);
  put(turtleHead, 1, 10 + n);
  put(snakeHead[n], 20, 1 + n);
  return canvas.blit(swirl, n, 24);
});

// 청룡
const DRAGON = {
  B: 'blue4', l: 'blue3', b: 'blue2', c: 'blue1', d: 'blue0', D: 'blue0', k: 'ink', y: 'gold3', Y: 'gold2',
  a: 'wood5', A: 'wood3', m: 'jade2', M: 'jade3', n: 'jade1', t: 'paper3', r: 'red0', R: 'red2', p: 'paper1',
  P: 'paper2', s: 'stone3', g: 'gold1', G: 'gold1',
};
const dragon = (rows) => sprite(rows, DRAGON);
const dragonHead = dragon([
  '.......a....a..a....a.',
  '.......aa..aA..aa..aA.',
  '........aa.aA...aa.aA.',
  '.........aaA.....aaA..',
  '..........aA......aA..',
  '...BBB....aA.....aA...',
  '..BllbB...BgYBBBaAb...',
  '.BklllbB.BlYGmMmmkb...',
  'BlllllbbBllmmkkkkyk...',
  'BllllbbbllbkkyGyykbc..',
  'llbbbbcbbllbbkkkkbcc..',
  'ckkbcktkbcbllllbbbcc..',
  'ktkktrkrkkcblllbbccd..',
  '.rrrrrrrrtkcbbbbccdd..',
  '..krRRRrrrkcbbbcccdd..',
  '.tkRtRktkkkbbbcccd....',
  '.ppPPPppppbbbccdd.....',
  '...pppppppsssdd.......',
  '......mm.mm...........',
]);
const dragonMane = dragon([
  '.mM.......',
  'mmMMMm....',
  'nmmMMMMMm.',
  '.nmmm.....',
  'mmMMMMMMm.',
  'nnmmmMMMm.',
  '.nnmmm....',
  'mmMMMMm...',
  'nmmMMMMMm.',
  '.nnmmm....',
  'mMMMMm....',
  '.nmmMMm...',
  '..nnm.....',
]);
const dragonArm = dragon([
  '......cbbbb.',
  '....cbbbbbbc',
  '..cbbBbbbcc.',
  '.cbbBbccd...',
  '.cbbbcd.....',
  'cbbbbcc.....',
  'bbcbbcbbt...',
  'bt.bbt.t....',
  't..bt.......',
  '....t.......',
]);
const dragonFoot = dragon([
  '....cbbbcc.',
  '...cBBbbbcc',
  '...cBbbbbcd',
  '....cbbbcd.',
  '..cBbccccd.',
  '.cBbbbc....',
  'bbcbbcc....',
  't.btcbt....',
  '..t........',
]);
const tailTuft = dragon([
  '....M..',
  '.M..MM.',
  '.MM.mM.',
  '.mMMmMm',
  '..mMmm.',
  '..nmmn.',
  '...nn..',
]);
/** 청룡이 탄 구름. 바람 무늬와 같은 소용돌이를 넣었다. */
const cloudBank = cloud([
  '....cWWc...........................cWWc....',
  '..cWWWWWWc........ccc.............cWWWWWc..',
  '.cWWcCCWWWWc....cWWWWWc...cWWc..cWWcCCWWWc.',
  '.WWcDDcCWWWWccccWWcCCWWcccWWWWWcWWWcDDcWWWC',
  'cWWWWWWCWWWWWWcWWWWcDcWWWWWcCCWWWWWWWWCWWWC',
  'CcWWWWCCccCCWWWcccWWWWcCCWWWcCWWWWcccWWWcCC',
  '.DCCCCDDCCDDCCCCCCCCDDDCCCcccCCCCCDDCCCDDD.',
]);

const dragonKnots = (n) => [
  [22, 14, 3.2, 6], [27, 15 + n, 3.4, 4], [25, 5.7 + n, 3.5, 3], [33, 5.7 + n, 3.6, 2],
  [41, 5.7 + n, 3.6, 1], [42, 15, 3.6, 1], [34, 18, 3.6, 2],
  [27, 20.5, 3.6, 4], [17, 21, 3.6, 5], [16, 27, 3.5, 6],
  [16, 34, 3.4, 6], [27, 34, 3.2, 6], [33, 32.5, 2.7, 6],
  [39, 31, 2.2, 6], [46, 28, 1.5, 6], [44 - n, 21, 1, 6],
];
const dragonSkin = ({ along, across, nx, ny, radius }) => {
  const light = lambert(nx * 0.95, ny * 0.95);
  if (across > 0.4 && radius > 2) return tone(['stone3', 'paper1', 'paper2'], 0.55 + light * 0.5 - (Math.floor(along) % 3 === 0 ? 0.35 : 0));
  return tone(['blue0', 'blue1', 'blue2', 'blue2', 'blue3', 'blue4'], 0.3 + light * 0.62 - ((Math.floor(along / 2) + (across > -0.2 ? 1 : 0)) % 2 ? 0.12 : 0));
};
const azureDragon = [0, 1].map((n) => {
  const points = trace(dragonKnots(n));
  const back = fins(new Canvas(48, 40), points, { from: 40, to: 130, every: 9, height: 3, colors: ['jade1', 'jade2', 'jade3'] });
  const canvas = assemble(48, 40, [back, 0, 0], [tailTuft, 40 - n, 14], [tube(48, 40, points, dragonSkin), 0, 0], [dragonMane, 21, 8 + n], [dragonHead, 3, 1 + n]);
  canvas.blit(outlined(dragonArm), 6, 20);
  canvas.blit(outlined(cloudBank), 1 + n, 31);
  canvas.blit(outlined(dragonFoot), 27, 27);
  curve(canvas, [[4, 9 + n], [0, 9], [-1, 4], [3, 3 + n]], ['gold2', 'gold3', 'gold3']);
  curve(canvas, [[4, 13 + n], [-3, 16], [0, 25], [7, 21 + n]], ['gold2', 'gold3', 'gold3', 'gold2']);
  return canvas;
});

export const beasts = {
  gangcheori,
  bulgasari,
  white_tiger: whiteTiger,
  vermilion_bird: vermilionBird,
  black_tortoise: blackTortoise,
  azure_dragon: azureDragon,
};
