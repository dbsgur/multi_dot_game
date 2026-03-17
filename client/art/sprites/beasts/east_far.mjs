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
    [16 - n * 2, 13 + n, 3, 6], [21 - n, 15 + n, 3, 5], [19, 5.6 + n, 3, 5], [27, 5.6 + n, 3.2, 5],
    [33.4, 5.6 + n, 3.3, 5], [36.4, 15, 3.4, 5], [29, 18.2, 3.4, 5],
    [20, 20.8, 3.4, 5], [8, 19.6, 3.4, 5], [11.5, 26, 3.2, 5],
    [14, 29.3, 2.9, 5], [22, 27.7, 2.9, 5], [28, 27.6, 2.5, 5],
    [35, 27.4, 2, 5], [38, 25, 1.4, 5], [35 + n, 19, 0.6, 5],
  ]);
  const back = fins(new Canvas(w, h), points, { from: 26, to: 92, every: 8, height: 2.6, colors: ['ink2', 'ink3', 'ink3', 'red2'] });
  return assemble(w, h, [back, 0, 0], [tube(w, h, points, gangSkin), 0, 0], [outlined(gangHead), 2 - n * 2, n]);
});

// 불가사리: 곰 몸에 코끼리 코와 소 꼬리. 등에 쇠 바늘이 눕고, 코로 부러진 칼을 들고 먹으려 한다.
const IRON = {
  K: 'ink3', S: 'stone1', s: 'stone2', L: 'stone3', d: 'ink2', k: 'ink', y: 'gold3', o: 'gold1', r: 'red1',
  G: 'gold2', t: 'paper3', w: 'paper3', b: 'blue3', B: 'blue5', h: 'wood2', H: 'wood1', e: 'wood3', E: 'wood4',
};
const iron = (rows) => sprite(rows, IRON);
// 이마에서 왼쪽 아래로 내려와 끝만 위로 말린 코.
const ironHead = iron([
  '..........LssSS.',
  '........LssSSSSS',
  '.......LsSSSSSSK',
  '......LsSkkSSSSK',
  '......LsSSkkkSKd',
  '......LsSyoSSSKd',
  '......LsSSSSSSKd',
  '......LsSSSSSKKd',
  '......LsKSSSKKd.',
  '......LsKttrKKd.',
  'Ls....LsK.tkKd..',
  'LsS..LsSK..KKd..',
  'LsSssSSSK.......',
  '.LsSSSSK........',
  '..KKKKK.........',
]);
const ironEar = iron(['.sSSS..', 'sSSSSK.', 'sSHhHSK', 'SSHHhKK', 'SKHHHKK', 'SKKKKKK']);
const ironBody = iron([
  '.....SSSSSSSS........',
  '...sSSSSSSSSSKKK.....',
  '..sSSSSSSSSKKKKKKK...',
  '.sSSSSSSSSKKKKKKKKKK.',
  '.SSSSSSSSKKKKKKKKKKK.',
  '.SSSSSSSKKKKKKKKKKKKd',
  '.SSSSSSKKKKKKKKKKKKKd',
  '.SSSSSKKKKKKKSSSKKKKd',
  '.SSSSSKKKKKKSSSSSKKKd',
  '.SSSSKKKKKKKSSSSSSKKd',
  '.SSSSKKddddKSSSSSSKKd',
]);
const ironLegs = [
  iron([
    '.sSSSKdddd.dsSSSSKKKd',
    '.sSSSKddd...dSSSSKKd.',
    '.sSSSKddd...dsSSSKKd.',
    '.sSSSKddd...dsSSSKKd.',
    '.sSSSKKdd...dsSSSKKd.',
    '.sSSSSKKdd..sSSSSSKKd',
    '.tStStKKSd..tStStSKKd',
  ]),
  iron([
    '.sSSSKdddd.dsSSSSKKKd',
    '.sSSSKdddd..dSSSSKKd.',
    'sSSSKKdddd..dsSSSKKd.',
    'sSSSKK.ddd..dsSSSKKd.',
    'sSSSKK..ddd.dsSSSKKd.',
    'sSSSSKK.ddd.sSSSSSKKd',
    'tStStKK.dSd.tStStSKKd',
  ]),
];
/** 뒤로 누운 굵은 쇠 바늘. */
function needle(x, y, angle, length) {
  const canvas = new Canvas(32, 28);
  const [dx, dy] = [Math.cos(rad(angle)), Math.sin(rad(angle))];
  for (let t = 0; t <= length; t += 0.4) {
    const [px, py] = [Math.round(x + dx * t), Math.round(y + dy * t)];
    const tip = t > length - 1.6;
    if (!tip) canvas.set(px + 1, py, t < length * 0.35 ? 'blue1' : 'blue2');
    canvas.set(px, py, tip ? 'paper3' : t < length * 0.35 ? 'blue2' : 'blue4');
  }
  return canvas.outline('ink');
}
const quills = [[25, 15, -28, 6], [24, 13, -34, 7], [22, 11, -42, 8], [20, 9, -50, 8], [18, 8, -58, 7]];
const cowTail = [
  iron(['.sS..', '..sS.', '..sS.', '..sS.', '..sS.', '..eEh', '.eEhH', '.eEhH', '.eehH', '..hH.', '..H..']),
  iron(['.sS..', '..sS.', '..sS.', '..sS.', '..sS.', '..eE.', '.eEhH', 'eEehH', 'eehH.', '.hH..', '.H...']),
];
const brokenSword = iron(['B.b.', 'Bwb.', 'Bwb.', 'Bkb.', 'Bwk.', 'Bwb.', 'Bwb.', 'GGGG', '.h..', '.h..']);
const bulgasari = [0, 1].map((n) => {
  const canvas = new Canvas(32, 28);
  const body = new Canvas(32, 28).blit(ironLegs[n], 6, 20).blit(ironBody, 7, 9 + n);
  canvas.blit(body.outline('ink'));
  canvas.blit(outlined(cowTail[n]), 25, 13 + n);
  for (const [x, y, angle, length] of quills) canvas.blit(needle(x, y + n, angle, length));
  canvas.blit(outlined(ironEar), 12, 3 + n);
  canvas.blit(outlined(brokenSword), 0, 8 + n);
  canvas.blit(outlined(ironHead), 0, 8 + n);
  return canvas;
});

// 여기부터 사신 넷. 저마다 금빛 구슬(주작은 금빛 볏)을 지녀 한 벌이 된다.

// 백호
const TIGER = {
  W: 'paper3', w: 'paper2', p: 'paper1', s: 'stone3', d: 'stone1', k: 'ink', i: 'ink3', B: 'blue5', b: 'blue3',
  n: 'rose', r: 'red1', R: 'red0', t: 'paper3', G: 'gold2', g: 'gold3',
};
const tiger = (rows) => sprite(rows, TIGER);
const tigerHead = tiger([
  '....WW...WWW.....',
  '...WiW..WiiiW....',
  '...WWWWWWWiiw....',
  '..WWkgGkWWWWWw...',
  '..WWWGGWWkWWWwp..',
  '.kkWWWWWWWkkkwp..',
  '.WkkWWWWkkkWWWwp.',
  '.BbkWWWWkBbbWWwp.',
  '.WbWWWWWWkbbWWkp.',
  'WWWWWWWWWWWWkkwps',
  'nnnWWWWWWWWWWwwps',
  'knkkWWWWWWWWkkkps',
  'kkkkkkkkWWkkkwps.',
  'tkRRRRRtkWWWWwps.',
  '.RrrrRRkWWWWwwps.',
  '.trrrRtkWWkkkps..',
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
/** 오른쪽을 비워 발을 그림의 가운데에 맞춘다. */
const whiteTiger = [0, 1].map((n) =>
  assemble(40, 26, [tigerTail[n], 22, 1 + n], [tigerLegs[n], 1, 18], [tigerTrunk, 13, 8 + n], [tigerHead, 1, 1 + n]),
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
  // 왼쪽을 비워 발을 그림의 가운데에 맞춘다.
  return new Canvas(40, 32).blit(canvas, 8, 0);
});

// 현무: 둥근 산 같은 등딱지를 뱀이 한 번 감고, 뒤에서 솟아 앞을 노려본다.
const TURTLE = {
  3: 'blue3', 2: 'blue2', 1: 'blue1', 0: 'blue0', k: 'ink', Y: 'gold3', y: 'gold2', g: 'gold1', h: 'wood2',
  w: 'paper3', P: 'paper2', p: 'paper1', s: 'stone3', J: 'jade3', j: 'jade2', n: 'jade1', r: 'red0', R: 'red2',
};
const turtle = (rows) => sprite(rows, TURTLE);
const turtleHead = turtle([
  '....33yy2.....',
  '..3332gg22....',
  '.3332222220221',
  '333kkkk2202202',
  'P33kYYk2202202',
  'pP22kk22202202',
  '.skkkkkk210210',
  '..2222211k0110',
  '...11111110000',
]);
const turtleLeg = turtle(['3222110', '3221110', '3222110', '3222211', 'w2w2w21']);
const turtleStep = turtle(['3222110', '3221110', '3222211', 'w2w2w21']);
const turtleLegFar = turtle(['1100', '1100', '1100', 's1s0']);

// 육각판 여섯. 판마다 왼쪽 위가 밝고 오른쪽 아래가 어둡다.
const turtleShell = turtle([
  '..........33322..........',
  '........333222211........',
  '......3k3322222111k......',
  '....32k332222211111k1....',
  '...322k322222111110k10...',
  '..322k32222211111100k10..',
  '..21kkk222221111100kk10..',
  '.kkk333k2222111100k21kkk.',
  '.3332222kkkkkkkkkk222110.',
  '33222211k33333222k3221100',
  '32222111k32222211k3211100',
  '32221110k32222110k2211000',
  '32211110k32211110k2111000',
]);
const shellRim = turtle([
  '.yYYyYYyYYyYYyyygyygggggggh.',
  '322k322k322k322k221k211k1100',
  '.22.222.222.221.211.111.100.',
]);

const snakeSkin = ({ along, across, nx, ny, radius }) => {
  const light = lambert(nx * 0.95, ny * 0.95);
  const mark = radius > 1.3 && Math.floor(along / 2.5) % 2 && Math.abs(across) < 0.5;
  return mark ? 'jade1' : tone(['jade1', 'jade2', 'jade3'], 0.42 + light * 0.55);
};
const snakeHead = [
  turtle([
    '...JJJJj..',
    'JJJJJJjjj.',
    'JJJkkkjjjn',
    'jjjkYkjjnn',
    'kwkkkkjjnn',
    '..rrrkjjn.',
    'RR.wjjnn..',
    '...jnn....',
  ]),
  turtle([
    '...JJJJj..',
    'JJJJJJjjj.',
    'JJJkkkjjjn',
    'jjjkYkjjnn',
    'kwkkkkjjnn',
    '.rrrkjjnn.',
    '..wjjnn...',
  ]),
];
const blackTortoise = [0, 1].map((n) => {
  const [w, h] = [40, 30];
  const canvas = new Canvas(w, h);
  const put = (part, x, y) => canvas.blit(outlined(part), x - 1, y - 1);
  const snake = (knots) => put(tube(w, h, trace(knots), snakeSkin), 0, 0);
  put(turtleLegFar, 17 + n, 25);
  put(turtleLegFar, 22, 25);
  snake([[29, 17, 1.6, 1], [33, 20, 1.7, 1], [37, 18, 1.8, 1], [37, 12, 1.8, 1], [37, 7 + n, 1.7, 1], [36.6, 4 + n, 1.6, 1], [34, 4 + n, 1.6, 1]]);
  put(turtleHead, 0, 15 + n);
  put(turtleShell, 9, 9);
  put(shellRim, 7, 22);
  snake([[32.4, 15, 1.7, 1], [29, 14.4, 1.7, 1], [26.6, 18, 1.7, 1], [25, 24.4, 1.5, 1]]);
  put(n ? turtleStep : turtleLeg, 10 - n, 24);
  put(turtleLeg, 26, 24);
  put(snakeHead[n], 27, 1 + n);
  return canvas;
});

// 청룡: 구름을 뚫고 S자로 굽이친다. 앞발에 여의주를 쥐었다.
const DRAGON = {
  5: 'blue5', 4: 'blue4', 3: 'blue3', 2: 'blue2', 1: 'blue1', 0: 'blue0', k: 'ink', Y: 'gold3', y: 'gold2', g: 'gold1',
  J: 'jade3', j: 'jade2', d: 'jade1', w: 'paper3', P: 'paper2', p: 'paper1', s: 'stone3', r: 'red0', R: 'red2',
  A: 'wood5', a: 'wood4', b: 'wood3', W: 'paper3', c: 'blue5', C: 'blue4', D: 'blue3',
};
const dragon = (rows) => sprite(rows, DRAGON);
const dragonHead = dragon([
  '............44433...........',
  '........J.J4333322...J......',
  '.......JJJJJ3333222.JJ......',
  '.444..44jjjkkkk322JJJj..JJ..',
  '4334444333kkYYYk2JJjjjJJJj..',
  '4kk3333333kwYkk32jJJJJJjj...',
  '33333333333kk33322djJjjd..J.',
  '322222222233333222JJjjJJJJj.',
  '2kkkwkkkwkk233322JJjJJJjjj..',
  '.wwrrrkrrrrk23322jJJJjjjd...',
  '.w.krrRRRRrkk2222djJjjJJ....',
  '...wkrRRRrwkk22211djjJJjJJ..',
  '...PwwwkwwPP222111ddjjjjj...',
  '..3pPPPPPPP22110..ddjjd.....',
  '....sppps..11.......dd......',
]);
const nearAntler = dragon([
  '...A....A.',
  '...A...Ab.',
  '..AA..AA..',
  '..Ab.AAb..',
  '..AAAAb...',
  '..AAab....',
  '.AAb......',
  '.Aab......',
  'AAb.......',
]);
const farAntler = dragon([
  '..a...a',
  '..a..ab',
  '.aa.ab.',
  '.abaab.',
  '.aaab..',
  'aab....',
  'ab.....',
]);
const pearl = [
  dragon(['.YYYy.', 'YwwYyy', 'YwYYyy', 'YYYyyg', 'yyyygg', '.yggg.']),
  dragon(['.YYYy.', 'YYwwyy', 'YwwYyy', 'YYYyyg', 'yyyygg', '.yggg.']),
];
const dragonClaw = dragon([
  'w.......w.......',
  '3w.....w3..4332.',
  '33w...w32.433221',
  '.31w.w3124322211',
  '..33133122221110',
  '...22222211100..',
  '.....1111100....',
]);
const tailTuft = [
  dragon([
    '...J....',
    'J..JJ..J',
    'JJ.jJ.JJ',
    'jJJjJJJj',
    '.jJJjJj.',
    '.djjjj..',
    '..ddj...',
  ]),
  dragon([
    '..J.....',
    '..JJ..J.',
    'J.jJ.JJ.',
    'JJJjJJjJ',
    'jJJJjJj.',
    '.djjjj..',
    '..ddj...',
  ]),
];
const cloudBank = dragon([
  '.....WWWWW.........WWWW............WWWWW....',
  '...cWWWWWWWc.....cWWWWWWc..WWW...cWWWWWWWc..',
  '.WWWWWWWWWWcWWc.WWWWWWWWcWWWWWWcWWWWWWWWcWW.',
  'cWWWWWWWWWcCWWWcWWWWWWWcCWWWWWcCWWWWWWWcCWWc',
  '.CcWWCccccCCcWWCCcWWccccCcWWccCCcWWCccccCWC.',
  '...CCDCCCCCD.DCCDCCCCCCD.DCCCCD.DCCDCCCCD...',
]);
/** 등마루의 불꽃 지느러미. 위쪽 둘은 뒤로, 옆의 둘은 아래로 눕는다. */
const dragonFins = [
  [dragon(['....J', '..JJj', '.JJj.', 'jjjj.', 'dddd.']), 27, 1],
  [dragon(['....J.', '..JJJ.', '.JJjj.', 'jjjjd.', 'dddddd']), 33, 0],
  [dragon(['dJJJ.', 'djjJJ', 'ddjjJ', '.ddjj', '..ddj']), 40, 4],
  [dragon(['dJJ.', 'djJJ', 'ddjJ', '.djJ', '.ddj', '..dj']), 43, 11],
];
const tailFin = dragon(['...J', '.JJj', 'Jjjd', 'jjdd']);
const upperBody = (n) => [
  [19, 14 + n, 2.6, 1], [25, 19 + n, 2.6, 1], [24, 7.6 + n, 2.7, 1], [32.6, 6.8 + n, 2.8, 1],
  [40, 6.2 + n, 2.9, 1], [43.6, 11, 2.9, 1], [40.8, 15.4, 2.9, 1],
  [38, 19.4, 2.9, 2], [32, 19.8, 2.9, 3], [26.6, 20.8, 2.9, 4],
  [18, 22.4, 2.9, 5], [13.6, 25, 2.9, 6], [15.6, 31, 3, 6],
  [16.4, 36, 3, 6], [20, 36, 3, 6], [24, 36, 3, 6],
];
const lowerBody = [
  [27, 36, 2.4, 1], [30, 32, 2.4, 1], [34, 30.6, 2.3, 1], [37.6, 32, 2, 1],
  [41, 33.4, 1.6, 1], [43.6, 32, 1.3, 1], [43, 28, 1, 1],
];
const dragonSkin = ({ along, across, nx, ny, radius }, shade = 0) => {
  const light = lambert(nx * 0.95, ny * 0.95) - shade;
  if (across > 0.42 && radius > 1.6) return Math.floor(along) % 3 === 0 ? 'stone3' : tone(['paper1', 'paper1', 'paper2', 'paper3'], 0.2 + light * 0.75);
  if (ny < -0.72) return nx < 0 ? 'blue5' : 'blue4';
  const row = Math.floor((across + 1) * 2.4);
  const scale = radius > 1.6 && Math.floor(along + (row % 2) * 2) % 4 === 0;
  return tone(['blue0', 'blue1', 'blue2', 'blue2', 'blue3', 'blue3'], 0.3 + light * 0.56 - (scale ? 0.17 : 0));
};
const azureDragon = [0, 1].map((n) => {
  const [w, h] = [48, 40];
  const canvas = new Canvas(w, h);
  const put = (part, x, y) => canvas.blit(outlined(part), x - 1, y - 1);
  put(tailTuft[n], 39, 22);
  put(tailFin, 32, 27);
  put(tube(w, h, trace(lowerBody), (hit) => dragonSkin(hit, 0.35)), 0, 0);
  dragonFins.forEach(([fin, x, y], i) => put(fin, x, y + (i < 3 ? n : 0)));
  put(tube(w, h, trace(upperBody(n)), dragonSkin), 0, 0);
  put(farAntler, 14, 1 + n);
  put(dragonHead, 3, 6 + n);
  put(nearAntler, 18, 0 + n);
  put(cloudBank, 2, 33);
  put(pearl[n], 3, 23);
  put(dragonClaw, 1, 26);
  curve(canvas, [[3, 9 + n], [-3, 8 + n], [0, -1], [6, 2 - n]], ['gold2', 'gold3', 'gold3']);
  curve(canvas, [[6, 2 - n], [8, 3], [9, 5], [12, 3 + n]], ['gold3', 'gold2']);
  curve(canvas, [[3, 11 + n], [0, 12 + n], [2, 16], [0, 21]], ['gold2', 'gold3', 'gold3']);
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
