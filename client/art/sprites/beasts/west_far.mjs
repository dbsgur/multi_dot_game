import { Canvas, sprite } from '../../lib/canvas.mjs';
import { lambert, tone } from '../../lib/shading.mjs';
import { colorIndex } from '../../palette.mjs';

/** 점들을 부드럽게 잇는 길. 점은 [x, y, 반지름]. */
function smooth(points, steps = 24) {
  const at = (i) => points[Math.max(0, Math.min(points.length - 1, i))];
  const out = [];
  for (let i = 0; i < points.length - 1; i++) {
    const [p0, p1, p2, p3] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    for (let s = 0; s < steps; s++) {
      const t = s / steps;
      out.push(p1.map((_, k) => {
        const [a, b, c, d] = [p0[k], p1[k], p2[k], p3[k]];
        return b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a)));
      }));
    }
  }
  return [...out, points.at(-1)];
}

/** 길을 따라 굴린 둥근 몸. belly가 있으면 나아가는 쪽의 왼편에 배를 그리고, 마디마다 금을 넣는다. */
function tube(width, height, points, { ramp, belly, seam = (s) => Math.floor(s) % 3 === 0, exposure = 0.5, contrast = 0.52 }) {
  const path = smooth(points);
  const hits = new Map();
  let along = 0;
  path.forEach(([cx, cy, radius], i) => {
    const [nx1, ny1] = path[Math.min(i + 1, path.length - 1)];
    const [px, py] = path[Math.max(i - 1, 0)];
    const length = Math.hypot(nx1 - px, ny1 - py) || 1;
    const [tx, ty] = [(nx1 - px) / length, (ny1 - py) / length];
    if (i) along += Math.hypot(cx - path[i - 1][0], cy - path[i - 1][1]);
    for (let y = Math.floor(cy - radius); y <= cy + radius; y++) {
      for (let x = Math.floor(cx - radius); x <= cx + radius; x++) {
        const [dx, dy] = [x - cx, y - cy];
        const inside = 1 - (dx * dx + dy * dy) / (radius * radius);
        const key = y * width + x;
        if (inside < 0 || x < 0 || x >= width || (hits.get(key)?.inside ?? -1) >= inside) continue;
        hits.set(key, { x, y, inside, along, across: (tx * dy - ty * dx) / radius, nx: dx / radius, ny: dy / radius });
      }
    }
  });
  const canvas = new Canvas(width, height);
  for (const { x, y, along: s, across, nx, ny } of hits.values()) {
    const light = exposure + lambert(nx * 0.9, ny * 0.9) * contrast;
    if (belly && across < -0.15) canvas.set(x, y, seam(s, x, y) ? belly[0] : tone(belly.slice(1), light + 0.15));
    else canvas.set(x, y, tone(ramp, light));
  }
  return canvas;
}

const stack = (width, height, ...layers) => {
  const canvas = new Canvas(width, height);
  for (const [layer, dx = 0, dy = 0] of layers) canvas.blit(layer, dx, dy);
  return canvas;
};
const inked = (layer, pad = 0) => stack(layer.width + pad * 2, layer.height + pad * 2, [layer, pad, pad]).outline('ink');

// ---- 히드라: 부채처럼 선 머리 다섯 ----

const WATER = ['blue1', 'jade1', 'jade2', 'jade3', 'blue5'];
const WATER_FAR = ['blue0', 'blue1', 'jade1', 'jade2', 'jade3'];
const THROAT = ['stone3', 'stone3', 'paper1', 'paper2'];
const THROAT_FAR = ['stone1', 'stone2', 'stone3', 'paper1'];
const HYDRA = {
  W: 'blue5', t: 'jade3', T: 'jade2', d: 'jade1', D: 'blue1', y: 'gold3', k: 'ink', m: 'red0', r: 'red2', f: 'paper3',
  b: 'paper1', B: 'stone3', c: 'gold2', C: 'gold1',
};
const HYDRA_FAR = {
  ...HYDRA, W: 'jade3', t: 'jade2', T: 'jade1', d: 'blue1', D: 'blue0', b: 'stone3', B: 'stone2', c: 'gold1', C: 'wood3',
};
const hiss = [
  '........c...',
  '....ttt..c..',
  '..tttTTTccC.',
  'WttkkTTTTCc.',
  'ttttykTTTdCc',
  'tttttTTTTdC.',
  'kfmfmmTTTdd.',
  '..mrrmmTdd..',
  '.bbbbbTdd...',
];
const shut = [
  '........c...',
  '....ttt..c..',
  '..tttTTTccC.',
  'WttkkTTTTCc.',
  'ttttykTTTdCc',
  'tttttTTTTdC.',
  'kmfmfmmTTdd.',
  '.bbbbbbTdd..',
];
const hissSmall = [
  '........c.',
  '...ttT.cC.',
  '.ttTTTccC.',
  'WtkkTTdCc.',
  'tttykTTdCc',
  'ttttTTTdC.',
  'kfmfmmTdd.',
  '..mrmTdd..',
  '.bbbbTd...',
];
const shutSmall = [
  '........c.',
  '...ttT.cC.',
  '.ttTTTccC.',
  'WtkkTTdCc.',
  'tttykTTdCc',
  'ttttTTTdC.',
  'kmfmfmTdd.',
  '.bbbbbTd..',
];
const head = (rows, colors = HYDRA) => inked(sprite(rows, colors), 1);

// 어깨와 엉덩이가 둥글고, 가슴과 배에 마디진 배판이 보인다. 뒤쪽 앞발은 그늘에 있다.
const HYDRA_TRUNK = [
  '...ttttttttttttttttttt....',
  '..tttttttttttttWWtttttTT..',
  '.bbttWWttTTttttttttTTttTT.',
  '.BbtttttttttTTtttttttttTTd',
  '.bbbttTTttTTTTTttTTttTTtTd',
  '..BbtttttTTTTTDttttttttTTd',
  '..bbtttttTTdddDtttttTTtTTd',
  '..DBttttTTDbBbDttttttTTTdd',
];
const HYDRA_LEGS = [
  [
    '.DdkttTTTdkBbBkTttttTTTTdd',
    '.DdktTTTdkbBbBkTTTTTTTTdd.',
    'DddkttTTTd.kkkkdTTTTTTddd.',
    'DddkttTTTTd...ttTTTTTTdd..',
    'fDfkfTfTfTd...fTfTfTdddd..',
  ],
  [
    '..kttTTTddkBbBkTttttTTTTdd',
    '.kttTTTDDDkBbBkTTTTTTTTdd.',
    'kttTTTkDdd.kkktTTTTTTddd..',
    'kttTTTTkddd.kttTTTTTTdd...',
    'kfTfTfTkfDfD.fTfTfTdddd...',
  ],
];

function hydra(step) {
  const [up, down] = step ? [1, 0] : [0, 1];
  const neck = (points, far) =>
    inked(tube(48, 40, points, far
      ? { ramp: WATER_FAR, belly: THROAT_FAR, exposure: 0.4 }
      : { ramp: WATER, belly: THROAT, exposure: 0.4 }));
  const tail = tube(48, 40, [[32, 33, 4], [37, 35, 3.2], [42, 36 - up, 2.2], [46, 34 - up * 2, 0.8]], { ramp: WATER, exposure: 0.36 });
  const trunk = sprite([...HYDRA_TRUNK, ...HYDRA_LEGS[step]], HYDRA);
  return stack(48, 40,
    [neck([[19, 31, 3.2], [16 - up, 21, 2.4], [15, 16 + down, 2.2], [10, 14 + down, 2]], true)],
    [neck([[28, 30, 3.2], [30 + up, 20, 2.4], [35, 14 + down, 2.2], [35, 8 + down, 2]], true)],
    [head(step ? hissSmall : shutSmall, HYDRA_FAR), 0, 7 + down],
    [head(step ? shutSmall : hissSmall, HYDRA_FAR), 26, 1 + down],
    [inked(tail)],
    [inked(stack(48, 40, [trunk, 12, 26]))],
    [neck([[24, 30, 3.8], [22 + up, 20, 2.9], [22, 12, 2.6], [19, 6 + up, 2.3]])],
    [neck([[31, 30, 3.4], [39, 28, 2.7], [44, 23, 2.3], [43, 18 + up, 2.1]])],
    [neck([[20, 31, 3.8], [15, 28, 2.8], [13, 25, 2.6], [10, 23 + up, 2.2]])],
    [trunk, 12, 26],
    [head(step ? shut : hiss), 7, up],
    [head(step ? hissSmall : shutSmall), 34, 13 + up],
    [head(hiss), 0, 18 + up],
  );
}

// ---- 와이번: 날개가 앞발인 풀빛 용 ----

const DRAKE = ['leaf1', 'leaf2', 'leaf3', 'leaf4', 'leaf5'];
const WYVERN = {
  l: 'leaf5', g: 'leaf4', G: 'leaf3', d: 'leaf2', D: 'leaf1', y: 'gold3', k: 'ink', m: 'red0', r: 'red2', f: 'paper3',
  h: 'wood5', H: 'wood3', b: 'paper1', B: 'straw3', s: 'paper1', S: 'stone1',
  A: 'leaf5', a: 'leaf4', M: 'red2', n: 'red1', N: 'red0', c: 'paper2',
};
const WYVERN_FAR = {
  ...WYVERN, l: 'leaf3', g: 'leaf2', G: 'leaf2', d: 'leaf1', D: 'leaf0', A: 'leaf3', a: 'leaf2', M: 'red1', n: 'red0', N: 'red0',
  f: 'paper1', c: 'stone3',
};
const wyvernHead = [
  '........hh.',
  '......ghH..',
  '.l.lgggH...',
  'lglggkkGhh.',
  'ggggkyyGGhH',
  'gggggykGGd.',
  'gggggggGdD.',
  'kfmfmfmGd..',
  '..rrmmGGd..',
  '..bbbbGd...',
  '...BBBd....',
];
const wyvernWing = [
  [
    '..c................',
    '..cAaa.............',
    '...AaMaaaaa........',
    '...AaMMMMMMaaaaa...',
    '...AaaMMMnnnnnnNaaa',
    '...AaMaaMMMnnnnN...',
    '...AaMMMaaMMnnN....',
    '..AaMMnnNNaaMMnN...',
    '..AaMaMnnnNNaaMN...',
    '..AaMMaMnnnN..aaN..',
    '..AaMMnaMnnN...a...',
    '.AaMMnnNaMnN.......',
    '.AaMMnnN.aMN.......',
    '.AaMnnN...aM.......',
    '.AannN.....a.......',
    '..Aan..............',
  ],
  [
    '...................',
    '...................',
    '..c................',
    '..cAaa.............',
    '...AaMaaaa.........',
    '..AaaMMMMnaaaa.....',
    '..AaMaaMMMnnnNaaaa.',
    '..AaMMMaaMMnnnnNN..',
    '..AaMMnnNaaMMnnN...',
    '.AaMMnnnnNNaaMnN...',
    '.AaMaMMnnnNN.aaM...',
    '.AaMMnaMMnnN...a...',
    '.AaMMnnNaMnN.......',
    '.AaMnnN..aMN.......',
    '.AannN....a........',
    '..Aan..............',
  ],
];
const wyvernLeg = [
  '..lggGd..',
  '.lgggGGd.',
  '.lggGGGd.',
  '.lggGGd..',
  '..lgGd...',
  '...lGd...',
  '...lGd...',
  '..lGd....',
  '.lggGd...',
  'fgfgfGd..',
];
const wyvernFarWing = [
  '.c......',
  '.cAa....',
  '..AaMMMM',
  '..AaMMMM',
  '...AaMMM',
  '...AaMnn',
  '...AaMnn',
  '....Aann',
  '....Aann',
  '.....Aan',
  '.....Aan',
  '.....Aan',
];
// 날개 팔이 몸통에서 이어져 나온 어깨.
const wyvernShoulder = ['lg...', 'lggG.', 'lgggG', '.ggGG'];
const sting = ['..s..', '..sS.', '.ssS.', '.ssS.', 'sssSS', 's.g.S', '..gd.', '..gd.'];

function wyvern(step) {
  const spine = [[32.6, 23, 1.2], [32.2, 25, 1.5], [29.5, 26, 2.1], [26, 24, 3], [22, 20.5, 4.4], [17, 18, 4.8], [14, 15, 3.2], [10, 14, 2.6]];
  const seam = (s, x, y) => (x < 23 ? Math.floor(x * 0.66 + y * 0.75) % 3 === 0 : Math.floor(s) % 3 === 0);
  const body = tube(36, 32, spine, { ramp: DRAKE, belly: ['straw2', 'straw3', 'paper1'], seam, exposure: 0.42 });
  const leg = (colors) => inked(sprite(wyvernLeg, colors), 1);
  return stack(36, 32,
    [inked(sprite(wyvernFarWing, WYVERN_FAR), 1), 10, step * 2],
    [leg(WYVERN_FAR), step ? 21 : 13, 20],
    [inked(stack(36, 32, [body, 0, step], [sprite(sting, WYVERN), 30, 15 + step]))],
    [leg(WYVERN), step ? 15 : 19, 20],
    [inked(sprite(wyvernWing[step], WYVERN), 1), 14, 1],
    [sprite(wyvernShoulder, WYVERN), 15, 16],
    [inked(sprite(wyvernHead, WYVERN), 1), 0, 6 + step],
  );
}

// ---- 키메라: 사자, 등에서 솟은 염소, 뱀 꼬리 ----

const LION = {
  H: 'wood5', h: 'straw3', f: 'straw2', F: 'wood2', d: 'wood1', c: 'wood1', w: 'paper2', r: 'red1',
  k: 'ink', y: 'gold3', n: 'wood1', m: 'red0', o: 'red2', t: 'paper3',
};
// 갈기 r은 아래 combed가 얼굴에서 바깥으로 빗은 가닥으로 바꾼다.
const lionHead = [
  '....r.rr..r........',
  '..rrHHrrrrrr.r.....',
  '..rHHhhrfFrrrr.....',
  '..HkkhhrfFrrrrr....',
  '.HhkykfFrrrrrrrr...',
  'HHHhhhfFrrrrrrrr.r.',
  'nnhhfffFrrrrrrrrrr.',
  'nwwwwfFrrrrrrrrrr..',
  '.tmmtmfFrrrrrrrrrr.',
  '.mmoomFrrrrrrrrrr..',
  '.tmmtwFrrrrrrrrr...',
  '..wwwFrrrrrrrrr....',
  '...rrrrrrrrrrr.....',
  '....r.rr.rrr.......',
  '.........r.........',
];
function combed(canvas) {
  const [mane, face] = [colorIndex('red1'), [5.5, 6.5]];
  for (let y = 0; y < canvas.height; y++) {
    for (let x = 0; x < canvas.width; x++) {
      if (canvas.get(x, y) !== mane) continue;
      const [dx, dy] = [x - face[0], y - face[1]];
      const far = Math.hypot(dx, dy);
      const strand = Math.floor((Math.atan2(dy, dx) + Math.PI + far * 0.05) * 3.5);
      if (strand % 2 === 0) canvas.set(x, y, far < 9.5 ? 'red2' : 'red1');
      else if (far > 8 || dy > 4.5) canvas.set(x, y, 'red0');
    }
  }
  return canvas;
}
const lionBody = [
  '.........HHHHHHHHH....',
  '........HhhhhhhHHHhf..',
  '......HhhhfhhhHHhhhff.',
  '...HhhhhfffffhHhhhhffF',
  '...HhhhfffffFhhhhhhffF',
  '...HhhfffffFdhhhhhffFF',
  '...HhhffffFFdhhhhffFFF',
  '...hhffFwwwwwdhhhfFFF.',
];
const lionLegs = [
  [
    '..cdhffFd.www.ddhhfFd.',
    '..cdhhfF.....ccdhhfFd.',
    '.ccdhhfF.....cdd.hhfF.',
    '.ccdhhfF....ccd..hhfF.',
    '.ccdhhfFF...ccd..hhffF',
    'cccdhhhffF.cccd.hhhhfF',
    'cdcdhdhdfF.cdcd.hdhdfF',
  ],
  [
    '...dhffFd.www.ddhhfFd.',
    '...hhfFdc.....dhhffcc.',
    '..hhfFddcc...hhhfFdcc.',
    '..hhfF..dcc..hhfF..dcc',
    '.hhfF...dcc..hhfF..dcc',
    'hhhhfF..cccc.hhhhfFccc',
    'hdhdfF..cdcd.hdhdfFcdc',
  ],
];
const GOAT = {
  w: 'paper2', W: 'paper3', s: 'paper1', S: 'stone3', d: 'stone2', o: 'wood3', O: 'wood1', k: 'ink', y: 'gold2', n: 'ink3', m: 'red0',
  b: 'stone3', g: 'gold3', G: 'gold2', e: 'red2', f: 'straw3', F: 'straw2',
};
const goatHead = [
  '.......oOOOo..',
  '.....oOOoooOO.',
  '....oOOo...oOo',
  '....OOo.....O.',
  '...WWO........',
  '..WWWwws.sS...',
  '.WWykwwsssS...',
  'WWWWwwwsS.....',
  'nWWwwwsS......',
  '.mwwsswsS.....',
  '..bs.wwsS.....',
  '..b..wwsS.....',
  '.....WwwsS....',
  '.....WwwsSd...',
];
/** 염소 목이 사자 등털에 파묻히는 자리. */
const goatRuff = ['.WwwwsSF', '..WfwsF.', '...F.F..'];
const goatFire = ['..e..', '.eGe.', 'eGggG', '.eGge'];
const SERPENT = { g: 'jade3', G: 'jade2', d: 'jade1', y: 'gold3', k: 'ink', f: 'paper3', m: 'red0', b: 'paper1', r: 'red2' };
const serpentHead = [
  '..ggG..',
  '.gykGd.',
  'gggGGGd',
  'fmmGGd.',
  '.bbGd..',
];

function chimera(step) {
  const spine = [[28, 18, 2], [31, 19.4, 2], [32.7, 17, 1.8], [32.4, 13, 1.6], [31.5, 10, 1.5]];
  const tail = tube(36, 30, spine, { ramp: ['jade1', 'jade2', 'jade3'], belly: ['stone3', 'paper1', 'paper2'] });
  return stack(36, 30,
    [inked(tail)],
    [inked(stack(36, 30, [sprite([...lionBody, ...lionLegs[step]], LION), 10, 14]))],
    [inked(sprite(goatHead, GOAT), 1), 12, step],
    [sprite(goatRuff, GOAT), 17, 15 + step],
    [inked(sprite(serpentHead, SERPENT), 1), 26, 7 - step],
    ...(step ? [[sprite(goatFire, GOAT), 8, 7]] : []),
    [inked(combed(sprite(lionHead, LION)), 1), 0, 10 + step],
  );
}

export const beasts = { wyvern: [wyvern(0), wyvern(1)], chimera: [chimera(0), chimera(1)], hydra: [hydra(0), hydra(1)] };
