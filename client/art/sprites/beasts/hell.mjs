import { Canvas, sprite } from '../../lib/canvas.mjs';
import { colorIndex } from '../../palette.mjs';

const INK = colorIndex('ink');

/** 겹쳐 놓고 바깥에 먹선을 두른다. 이미 먹선을 두른 조각의 둘레는 두 겹이 되지 않게 건너뛴다. */
function assemble(width, height, ...parts) {
  const canvas = new Canvas(width, height);
  for (const [part, dx, dy] of parts) canvas.blit(part, dx, dy);
  const before = new Canvas(width, height).blit(canvas);
  const coloured = (x, y) => before.get(x, y) !== 0 && before.get(x, y) !== INK;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (before.get(x, y)) continue;
      if (coloured(x - 1, y) || coloured(x + 1, y) || coloured(x, y - 1) || coloured(x, y + 1)) canvas.set(x, y, INK);
    }
  }
  return canvas;
}

/** 앞뒤로 겹치는 것 사이에 먹선이 남도록 조각 하나에 미리 외곽선을 두른다. 사방 한 칸씩 커진다. */
const framed = (part) => new Canvas(part.width + 2, part.height + 2).blit(part, 1, 1).outline('ink');

const IMP = {
  R: 'red3', r: 'red2', d: 'red1', D: 'red0', h: 'paper2', H: 'paper1', n: 'stone2', y: 'gold3', e: 'ink', t: 'paper3',
  m: 'red0', g: 'gold1', G: 'gold2', Y: 'gold3', W: 'paper3', k: 'ink2', K: 'ink3',
};
const imp = (rows) => sprite(rows, IMP);
const impHead = imp([
  'h......h..',
  'hH....Hh..',
  '.hHRrrHn..',
  '..RRrrrr..',
  'R.RrrrrrdD',
  'RreRrrredD',
  '.ryerreyd.',
  '..yyrryyD.',
  '..rrrrrrD.',
  '..tmtmtd..',
  '...mmmd...',
]);
const impBody = imp([
  '.....RRrrd.',
  '....RrRrrrd',
  '....Rr.rrrd',
  'RRrrr.Rrrdr',
  '.rr..rrrrrd',
]);
const impLegs = [imp(['.Rrd.rrd', 'KKk..KKk']), imp(['Rrd..rrd', 'KKk...KK'])];
const ember = [
  imp(['..G.', '.GG.', 'GYGg', 'GWYg', 'gYYg', '.gg.']),
  imp(['.G..', '..G.', '.GYg', 'GYWg', 'gYYg', '.gg.']),
];
const impTail = [
  imp([
    '...r.', '..Rrd', '.Rrrr', '...r.', '...r.', '...rd', '...Rd', '...Rd', '..Rr.', '..Rd.', '.Rr..', '.Rd..',
    'Rr...', 'd....',
  ]),
  imp([
    '..r..', '.Rrd.', 'Rrrrd', '..r..', '..rd.', '...rd', '...Rd', '...Rd', '..Rr.', '..Rd.', '.Rr..', '.Rd..',
    'Rr...', 'd....',
  ]),
];
const impSprite = [
  assemble(18, 20, [impTail[0], 12, 2], [impLegs[0], 4, 17], [impBody, 1, 12], [impHead, 3, 1], [ember[0], 1, 9]),
  assemble(18, 20, [impTail[1], 12, 2], [impLegs[1], 4, 17], [impBody, 1, 12], [impHead, 3, 2], [ember[1], 1, 9]),
];

const DEVIL = {
  R: 'red2', r: 'red1', d: 'red0', L: 'red3', h: 'wood5', H: 'wood4', n: 'wood3', N: 'wood2', y: 'gold3', e: 'ink', t: 'paper3',
  m: 'ink2', w: 'plum1', W: 'plum0', v: 'plum2', V: 'plum3', M: 'paper1', s: 'stone3', S: 'stone1', u: 'wood2', U: 'wood1',
  f: 'wood2', F: 'wood3', k: 'wood1', K: 'wood0', g: 'gold2', G: 'gold1', b: 'ink3', B: 'ink2',
};
const devil = (rows) => sprite(rows, DEVIL);
const devilHead = devil([
  '.hHHh.....hHHn..',
  'hHnnHh...hHnnHn.',
  'Hn..nHRrrHn..nHn',
  'Hn..LRRRrrd..nHn',
  'nHn.RRRRrrrd.nHN',
  '.nHeeRRreeed.HN.',
  'h.nRyeReyrrdnHN.',
  'HhHRyyRyyrrdnHhn',
  '.nn.RRrrrrrd.nN.',
  '....tmmmmmtd....',
  '....tRmmmrtd....',
  '.....RRrrdd.....',
  '......rBBd......',
  '.......BB.......',
]);
const devilTorso = devil([
  '......LLRRrrrrrrrrd...',
  '.....LRRRRrrrrrrrrdd..',
  '....LRRRRRRdrrrrrrrdd.',
  '.LR.RRRRRRRdrrrrrerrd.',
  'LRRrRRReRRRdrrrrderrrd',
  'RRrRRRreRRddrrrddederd',
  'RrrRRrrerrrdrrrdde.drd',
  '.rrdrdd.bbbgGbbB...drd',
  '.........bbbbBBB..Rrd.',
  '.........bbbbBB...rd..',
]);
const devilLegs = [
  devil([
    '.FFffk.FFffk..', 'FFfffk.FFffkk.', 'FFffk..FFffk..', '.FFfk...FFfk..', '..FfkK...FfkK.', '..Ffk....Ffk..',
    '.sSSS...sSSS..',
  ]),
  devil([
    '.FFffk.FFffk..', 'FFfffk..FFffk.', 'FFffk...FFffkk', 'FFfk.....FFfk.', '.FfkK.....FfkK', '.Ffk......Ffk.',
    'sSSS.....sSSS.',
  ]),
];
/** 어깨에서 솟아 손목뼈에서 꺾이고 손가락뼈로 펴지는 박쥐 날개. 막의 아랫단은 뼈 사이마다 오목하다. */
function batWing(tips) {
  const canvas = new Canvas(17, 23);
  const wrist = [8, 1];
  const outline = [[0, 13], [3, 6], wrist, [12, 3], tips[0]];
  for (let i = 0; i < tips.length - 1; i++) {
    const [a, b] = [tips[i], tips[i + 1]];
    outline.push([(a[0] + b[0]) * 0.36 + wrist[0] * 0.28, (a[1] + b[1]) * 0.36 + wrist[1] * 0.28], b);
  }
  const inside = (x, y) => outline.reduce((odd, [x1, y1], i) => {
    const [x0, y0] = outline.at(i - 1);
    return y0 > y !== y1 > y && x < ((x1 - x0) * (y - y0)) / (y1 - y0) + x0 ? !odd : odd;
  }, false);
  for (let y = 0; y < 23; y++) {
    for (let x = 0; x < 17; x++) if (inside(x + 0.01, y + 0.01)) canvas.set(x, y, x * 0.8 + y > 19 ? 'plum0' : 'plum1');
  }
  for (const [x, y] of tips.slice(1, -1)) canvas.line(...wrist, x, y, 'plum2');
  canvas.line(0, 13, 3, 6, 'plum2').line(3, 6, ...wrist, 'plum3').line(...wrist, 12, 3, 'plum3').line(12, 3, ...tips[0], 'plum2');
  return canvas.set(8, 0, 'paper1');
}

const nearWing = [batWing([[14, 11], [12, 18], [7, 20], [0, 18]]), batWing([[14, 12], [13, 19], [7, 20], [0, 18]])];
/** 먼 쪽 날개는 삼지창과 뿔 사이로만 보인다. */
const farWing = devil([
  '...M....',
  '...V....',
  '..VvV...',
  '.VvwvVv.',
  '.vwwvwwv',
  'VvwwvwWW',
  'vwwwvwWW',
  'vwwwvwWW',
  'vwwwvWWW',
]);
const trident = devil([
  'M.M.M',
  'M.M.s',
  'M.M.s',
  'M.M.s',
  'MsMss',
  '.Mss.',
  '..s..',
  '.gGG.',
  ...Array.from({ length: 18 }, (_, i) => (i % 2 ? '..U..' : '..u..')),
]);
const hornedDevil = [0, 1].map((step) =>
  assemble(
    32, 32,
    [framed(farWing), 6, step], [framed(nearWing[step]), 15, step],
    [framed(devilLegs[step]), 8, 23], [framed(trident), 0, 3 + step], [framed(devilTorso), 1, 14 + step],
    [framed(devilHead), 6, 4 + step],
  ),
);

const CERBERUS = {
  f: 'ink2', F: 'ink3', L: 'stone2', d: 'ink', p: 'plum0', y: 'gold3', n: 'ink', t: 'paper3', m: 'red1', M: 'red0', c: 'red2', C: 'gold2',
  s: 'jade2', S: 'jade3', z: 'jade1', w: 'stone3',
};
const cerb = (rows) => sprite(rows, CERBERUS);
const houndOpen = cerb([
  '.....F...F.....',
  '.....FF..FF....',
  '.....FMf.FMf...',
  '....LFFFFFffd..',
  '.LLLFccFFFfffd.',
  'nnLFFycFfffdcC.',
  'nFFFffffffdcCcM',
  'tftfftfffdcCcM.',
  't.mmmmmfdcCcM..',
  '.mmmmmmfcCcM...',
  'tFtffffdccM....',
  'FFFFffd.M......',
  '.ffffd.........',
]);
const houndShut = cerb([
  '.....F...F.....',
  '.....FF..FF....',
  '.....FMf.FMf...',
  '....LFFFFFffd..',
  '.LLLFccFFFfffd.',
  'nnLFFycFfffdcC.',
  'nFFFffffffdcCcM',
  'FFFfffffFdcCcM.',
  'tmtmtmtfdcCcM..',
  'FFtFFfffcCcM...',
  'FFFfffd.ccM....',
  '.fffd...M......',
]);
const cerbBody = cerb([
  '..............................F......',
  '.............FF..............FFf.....',
  '............FFFf............FFFff....',
  '...........FFFfff..........FFFFfff...',
  '...........FFfffff........FFFFffff...',
  '............FFfffffd..d..FFFffffff...',
  '............FFffffffdd.dFFFFffffff...',
  '............FFFfffFFFFFFFFFFffFFFF...',
  '............FFFFFFFFFFFFFFFffFFFFFf..',
  '.............FFFFFfFFFFFFfffFFFFFFff.',
  '..............FFFfFFFFFFffffFFFFFffff',
  '.............FFFffFFFFffffffFFFFfffff',
  '............FFFfffFFfffffffffFFffffff',
  '............FFffffffffffffffffffffffd',
  '...........FFfffffffffdffffddddfffffd',
  '..........FFffffffffdddddddddddffffd.',
  '..........FFfffffffddd...ddddddffffd.',
]);
const cerbLegs = [
  cerb([
    '.FFfffd.pppp.....ppFffffd.', '.Fffffd.ppp.....pp.Fffffd.', '.Ffffd..ppp.....pp..Ffffd.',
    '..Fffd..pp......pp...Fffd.', '..Fffd.ppp.....ppp..FFffd.', '..Fffd.ppp.....pp..FFffd..',
    '.wFwfd.pppp...pppp.wFwfd..',
  ]),
  cerb([
    '.FFfffd.pppp.....ppFffffd.', 'FFfffd...ppp....pp..Ffffd.', 'FFffd....ppp....pp..Ffffd.',
    'Fffd......pp.....pp..Fffd.', 'Fffd.....ppp.....pp..Fffd.', 'Fffd.....pp.....pp..FFffd.',
    'wFwfd...pppp...pppp.wFwffd',
  ]),
];
const snake = [
  cerb([
    '..SSs..', '.SyssS.', '.Ssssss', '.Ssmmmt', '..ssss.', '..Sss..', '..zss..', '...Sss.', '...zss.', '....Sss',
    '....zss', '...Sss.', '..Sss..', '..zss..',
  ]),
  cerb([
    '.SSs...', 'SyssS..', 'Ssssss.', 'Ssmmmt.', '.ssss..', '..Sss..', '..zss..', '...Sss.', '...zss.', '....Sss',
    '....zss', '...Sss.', '..Sss..', '..zss..',
  ]),
];
/** 검은 털이 검은 바위에 묻히지 않게 빛을 받는 위와 왼쪽 가장자리를 밝힌다. */
function rimLit(part) {
  const out = new Canvas(part.width, part.height).blit(part);
  const fur = [colorIndex('ink2'), colorIndex('ink3')];
  for (let y = 0; y < part.height; y++) {
    for (let x = 0; x < part.width; x++) {
      if (fur.includes(part.get(x, y)) && !(part.get(x, y - 1) && part.get(x - 1, y))) out.set(x, y, 'stone1');
    }
  }
  return out;
}

/** 용암 빛. 등선 끝에서 엉덩이, 뒷다리 바깥까지 붉은 한 줄로 잇는다. 가장 불룩한 곳이 더 밝다. */
function emberLit(part) {
  const out = new Canvas(part.width, part.height).blit(part);
  for (let y = 0; y < part.height; y++) {
    for (let x = 28; x < part.width; x++) {
      const edge = !part.get(x + 1, y) || (y < 12 && !part.get(x, y - 1));
      if (part.get(x, y) && edge) out.set(x, y, x > 35 ? 'red2' : 'red1');
    }
  }
  return out;
}

/** 아래 머리의 목. 목걸이 뒤로 두 칸 드러나 가슴으로 이어진다. */
const lowNeck = cerb([
  '......FF.',
  '......FFF',
  '.....FFFf',
  '....FFFf.',
  '...FFFf..',
  '..FFff...',
  '.FFff....',
  '.fff.....',
]);

const cerberus = [0, 1].map((step) => {
  const torso = new Canvas(38, 23).blit(cerbLegs[step], 9, 16).blit(cerbBody, 0, step);
  const heads = [houndOpen, step ? houndShut : houndOpen, step ? houndOpen : houndShut];
  const [low, near, far] = heads.map((head) => framed(rimLit(head)));
  return assemble(
    40, 32,
    [framed(snake[step]), 31, 1 + step], [framed(emberLit(rimLit(torso))), 0, 7],
    [far, 17, step], [near, 0, 1 + step], [low, 0, 13 + step], [lowNeck, 9, 19 + step],
  );
});

const GHOST = {
  W: 'paper1', L: 'stone3', F: 'stone2', f: 'stone1', d: 'ink3', k: 'ink', K: 'ink2', y: 'gold3', h: 'ink3', H: 'stone1', b: 'wood3', B: 'wood5',
  q: 'wood2', s: 'straw2', S: 'straw1', p: 'paper2', m: 'red0',
};
const ghost = (rows) => sprite(rows, GHOST);
const ghostHead = ghost([
  '...hh.h...',
  '.WLLhhHhh.',
  'WLLLFFhHhh',
  'ddLddFfhhh',
  'yyLyyFfhHh',
  'WLLLFF.hhh',
  '.kkFf...hh',
  '.mkf....hh',
  '........Hh',
  '........h.',
  '.........h',
]);
const ghostBody = ghost([
  '..........LF.',
  '..........LF.',
  '..........LF.',
  '.........LLFf',
  '.........LLFf',
  '..LLLL.LLfLFf',
  '.LWWLLLLLdFFf',
  'LWWWLLLLFdFf.',
  'LWWLLdLLFdFf.',
  'LLLLLLLFFdFf.',
  'LLLLLFFFfdFf.',
  '.LLFFFFffFf..',
]);
const ghostRag = ghost([
  '.....sSsS',
  '.sssSssSS',
  '....sssSS',
  '....s.sSS',
  '......s.S',
  '........S',
]);
const bowl = ghost([
  'pppppp',
  'BKKKKb',
  'BppBBb',
  '.BBbq.',
]);
const ghostArm = ghost([
  'L....L....',
  'f....L....',
  'f....L....',
  '.f...LF...',
  '..f..LF...',
  '...f.LLLFF',
  '.......FFf',
]);
const ghostLegs = [
  ghost(['.LF..LF', '.LF..LF', '.LF..Lf', '.Lf..Lf', 'LLf.LFf']),
  ghost(['.LF..LF', '.LF..LF', '.LF..Lf', 'LFf..Ff', 'Lf..LFf']),
];
const hungryGhost = [0, 1].map((step) =>
  assemble(
    22, 24,
    [ghostLegs[step], 8, 18], [ghostBody, 3, 7 + step], [ghostRag, 6, 16 + step], [framed(ghostHead), 9, step],
    [framed(ghostArm), 0, 4 + step], [framed(bowl), 0, 1 + step],
  ),
);

const MESSENGER = {
  k: 'ink2', K: 'ink3', S: 'stone1', e: 'ink', W: 'paper3', w: 'paper2', p: 'paper1', q: 'stone3', r: 'red2', R: 'red3', d: 'red1',
  m: 'red0', g: 'gold2', u: 'wood2',
};
const messenger = (rows) => sprite(rows, MESSENGER);
const gat = messenger([
  '......SKKkkk......',
  '......SKKkkk......',
  '......SKKkkk......',
  '......SKKkkk......',
  '......dddddm......',
  '..SSSSKKKKKkkkkk..',
  'SSKKKKKKKkkkkkkkkk',
  '..eeeeeeeeeeeeee..',
]);
const messengerFace = messenger([
  'epwwwwpee',
  'eWWWWWpqe',
  'WeeWeewqe',
  'gWeWWepqg',
  'epWWWwpqe',
  'g.WmmWp.g',
  'e..wpq..e',
  'g...q...g',
]);
const messengerRobe = messenger([
  '.....SSWWwKKk.....',
  '...SSKKKWwKKKkk...',
  '..SKKKKKKWwKKKkk..',
  '.SKKKKKKKkWKKKKkk.',
  '.SKKKkKKKKwpKkKkk.',
  'SKKKkSKKKKwKpkKKkk',
  'SKKKkddddddddkkKkk',
  'SKKKkSKKKwKKpkkKkk',
  '.SKKkSKKKwKKKkkKkk',
  '.WWp.SKKKKKKKkkkk.',
  '..w.SKKKKkKKKKk...',
  '....SKKKKkKKKKk...',
  '....SKKKKkkKKKkk..',
  '...SKKKKKkkKKKKk..',
]);
const messengerHem = [
  messenger(['...SKKKKKkkKKKKkk..', '.....eppe..eppe....']),
  messenger(['..SKKKKKkkKKKKKk...', '....eppe..eppe.....']),
];
const messengerHand = messenger(['.WWwS', 'WwWpK']);
const ropeCoil = [
  '..RrdR..',
  '.Rr..Rd.',
  'Rd....rd',
  'rR....Rr',
  'dr....dR',
  'Rd....rd',
  'rR....Rr',
  '.rR..dR.',
  '..drRrd.',
];
const rope = [
  messenger([...ropeCoil, '....rRd.', '.....rR.', '....Rd..']),
  messenger([...ropeCoil, '...dRr..', '..rR....', '..dR....']),
];
const scroll = messenger(['uwwwpu', 'uwwppu']);
const deathMessenger = [0, 1].map((step) =>
  assemble(
    24, 32,
    [messengerHem[step], 5, 29], [messengerRobe, 5, 15 + step], [messengerFace, 9, 9 + step], [gat, 4, 1 + step],
    [framed(scroll), 12, 22 + step], [framed(rope[step]), 0, 18], [framed(messengerHand), 2, 17 + step],
  ),
);

const NINE = {
  A: 'paper3', a: 'paper2', b: 'wood5', c: 'wood4', g: 'gold2', G: 'gold1', k: 'ink', r: 'red2', R: 'red1',
  B: 'blue3', C: 'blue2', D: 'blue4', E: 'blue5', d: 'wood3',
};
const nine = (rows) => sprite(rows, NINE);

/** 뿌리에서 부채처럼 퍼지는 꼬리 하나. 칸마다 잘게 나누어 재서 가장자리가 고르다. 끝에는 여우불이 붙었다. */
function flameTail(from, to, length) {
  const canvas = new Canvas(40, 34);
  const at = (x, y) => {
    const [dx, dy] = [x - 21, 24 - y];
    const reach = Math.hypot(dx, dy);
    const t = reach / length;
    const axis = ((from + (to - from) * t * t) * Math.PI) / 180;
    const around = Math.atan2(dy, dx);
    if (t > 1 || Math.cos(axis - around) < 0) return null;
    const off = reach * Math.sin(axis - around);
    const half = t < 0.7 ? 0.8 + t * 1.75 : 2.05 * ((1 - t) / 0.3) ** 0.85;
    return Math.abs(off) <= half ? { t, lit: off * Math.cos(axis - Math.PI / 4) } : null;
  };
  for (let y = 0; y < 33; y++) {
    for (let x = 0; x < 39; x++) {
      const samples = [];
      for (let j = -2; j <= 2; j++) for (let i = -2; i <= 2; i++) samples.push(at(x + i / 5, y + j / 5));
      const hits = samples.filter(Boolean);
      if (hits.length < 12) continue;
      const t = hits.reduce((sum, hit) => sum + hit.t, 0) / hits.length;
      const lit = hits.reduce((sum, hit) => sum + hit.lit, 0) / hits.length;
      const fur = lit > 0.75 ? 'wood5' : lit > -0.5 ? 'paper2' : 'paper3';
      canvas.set(x, y, t > 0.92 ? 'red2' : t > 0.84 ? 'gold1' : t > 0.76 ? 'gold2' : t > 0.68 ? 'gold3' : fur);
    }
  }
  return canvas.outline('ink');
}

/** 꼬리 아홉. 양쪽 끝에서 가운데로 겹치고 꼬리마다 먹선이 있어 하나씩 세어진다. 뿌리 쪽은 먹선 대신 털 주름으로 잇는다. */
function fanTails(sway) {
  const canvas = new Canvas(40, 34);
  for (const i of [0, 8, 1, 7, 2, 6, 3, 5, 4]) {
    const lean = i % 2 ? sway : -sway;
    const to = 108 - i * 16 + lean;
    const length = (i % 2 ? 16.4 : 17.7) + 3 * Math.max(0, Math.sin((to * Math.PI) / 180));
    canvas.blit(flameTail(96 - i * 13.2, to, length));
  }
  for (let y = 12; y < 34; y++) {
    for (let x = 10; x < 34; x++) {
      const buried = [[1, 0], [-1, 0], [0, 1], [0, -1]].every(([dx, dy]) => canvas.get(x + dx, y + dy));
      if (canvas.get(x, y) === INK && buried && Math.hypot(x - 21, y - 24) < 10.5) canvas.set(x, y, 'wood4');
    }
  }
  return canvas;
}

const nineHead = nine([
  '.....g...g....',
  '.....gG..gG...',
  '.....ARG.ARG..',
  '.....ARRcARRc.',
  '.....AARcAARc.',
  '.....AAAaaARcb',
  '.....AAaaaaaab',
  '....AAaakkrab.',
  '..AAAaarkkabb.',
  'kAAAAaaaaaabbA',
  'AAAAaaaaaabbAA',
  '.kkkAaaabbAAa.',
  '..AAAbbbbAAa..',
]);
const nineBody = nine([
  '.......AAAa.............',
  '......AAAaaAAAAAaaa.....',
  '.....AAAAaaaaaaaaaaab...',
  '.....AAAAaaaaaaaaaaabb..',
  '.....AAAAaaaaaaaaaaabb..',
  '.....AAAAaaaaabaaaaabbc.',
  '......AAAaaabbbbaaaabbc.',
]);
const nineLegs = [
  nine([
    '......AAaabb...bbaaabc..', '......Aaab.c.....baabbc.', '......Aab.cc.....caabc..', '.....Aab..cc......caab..',
    '.....Aab...cc.....caab..', '....Aab....cc....caab...', '....gGd...dd.....gGd....',
  ]),
  nine([
    '......AAaabb...bbaaabc..', '.....Aaab.cc.....baabbc.', '....Aaab..cc.....caabc..', '...Aab...cc........caab.',
    '...Aab...cc........caab.', '..Aab....cc.......caab..', '..gGd...dd........gGd...',
  ]),
];
const orb = [nine(['.EE.', 'EEDD', 'EDBB', '.BC.']), nine(['.ED.', 'EEDB', 'EDDB', '.BC.'])];
/** 꼬리가 뒤로 길어 발이 왼쪽에 몰린다. 뒤집어도 제자리에 서 있게 앞쪽을 비워 발을 가운데에 둔다. */
const FOX_LEAD = 10;
const nineTailedFox = [0, 1].map((step) =>
  assemble(
    40 + FOX_LEAD, 34,
    [fanTails(step ? 2.5 : -2.5), FOX_LEAD, 0],
    [framed(assemble(26, 24, [nineLegs[step], 0, 17], [nineBody, 0, 10 + step], [nineHead, 3, step])), FOX_LEAD + 2, 8],
    [framed(orb[step]), FOX_LEAD, 15 - step],
  ),
);

export const beasts = {
  imp: impSprite,
  horned_devil: hornedDevil,
  cerberus,
  hungry_ghost: hungryGhost,
  death_messenger: deathMessenger,
  nine_tailed_fox: nineTailedFox,
};
