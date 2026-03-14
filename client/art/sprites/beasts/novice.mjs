import { Canvas, sprite } from '../../lib/canvas.mjs';
import { colorIndex } from '../../palette.mjs';
import { monsters } from '../monsters.mjs';

function assemble(width, height, ...parts) {
  const canvas = new Canvas(width, height);
  for (const [part, dx, dy] of parts) canvas.blit(part, dx, dy);
  return canvas.outline('ink');
}

const RABBIT = {
  w: 'paper3', W: 'paper2', s: 'paper1', d: 'stone3', k: 'ink2', K: 'ink3', e: 'ink', r: 'rose',
  b: 'blue0', B: 'blue1', C: 'blue3',
};
const rabbit = (rows) => sprite(rows, RABBIT);
const inkRabbit = [
  assemble(16, 16, [rabbit([
    '...kk....kk...',
    '...Kk...Kk....',
    '...wk...wk....',
    '...wr..ws.....',
    '...wrw.ws.....',
    '..wwwwwwW.....',
    '.wwwwwwwWW....',
    '.wewwwwWwwww..',
    'rwewwwWwwwwww.',
    'wwwwrwWwwwwwWs',
    '.wwwwWWwwwwWww',
    '..sssWWwwwWWsd',
    '..wwWswWWWWsd.',
    '.Kkk.sKkkkkk..',
  ]), 1, 1]),
  // 뛰어오른 장면. 발에서 먹이 한 방울 튄다.
  assemble(16, 16, [rabbit([
    '.....kk...kk..',
    '.....Kk..Kkk..',
    '....wrk.wsk...',
    '....wr.wws....',
    '..wwwwwws.....',
    '.wwwwwwW......',
    '.wewwwWwwwW.ww',
    'rwewwwwwwwwwww',
    'wwwwrwWwwwwwWs',
    '.wwwwWwwwwwws.',
    '.Kwss.dwwwwss.',
    'Kkk..B..dswKk.',
    '....CBb....kkk',
    '....BbB.......',
  ]), 1, 1]),
];

const SQUIRREL = {
  f: 'skin1', F: 'skin2', m: 'wood2', d: 'wood1', w: 'paper2', e: 'ink', n: 'wood0', p: 'rose',
  c: 'wood2', C: 'wood4', g: 'wood3', D: 'wood0', k: 'wood1', M: 'wood2',
};
const squirrel = (rows) => sprite(rows, SQUIRREL);
const squirrelBody = squirrel([
  '....k.......',
  '...gkc......',
  '.gCgcgcc....',
  'gCgcgcdcd...',
  'DDDDDDDDD...',
  '.fFFfffffm..',
  'fFeFffffm...',
  'nFeFfffmm...',
  'fpFFwwffm...',
  '.wwwwwwfm...',
  '..wwwffmmm..',
  '.FfFfmfffmd.',
  '.mmwwfFfffmd',
  '...wwffffffd',
  '...wwfffffmd',
]);
const squirrelFeet = squirrel(['..mmm.mmmmd.']);
const squirrelTails = [
  squirrel([
    '....FFF..',
    '..FFffff.',
    '.FFfffffm',
    '.FffdddfM',
    '.Ffdfffdm',
    '.FffffmdM',
    '.FffffmdM',
    'FFffffdfM',
    'FffffdffM',
    'FfffffffM',
    'FffffffmM',
    'FffffffM.',
    'FfffffmM.',
    'FffffmmM.',
    'fffffmM..',
    'fffmMM...',
  ]),
  squirrel([
    '.....FF..',
    '...FFfff.',
    '..FFffffm',
    '..FffddfM',
    '..Ffdffdm',
    '.FFffffdM',
    '.FffffmdM',
    '.FffffdfM',
    'FFfffdffM',
    'FfffffffM',
    'FffffffmM',
    'FffffffM.',
    'FfffffmM.',
    'FffffmmM.',
    'fffffmM..',
    'fffmMM...',
  ]),
];
const acornSquirrel = [
  assemble(20, 18, [squirrelTails[0], 10, 1], [squirrelFeet, 1, 16], [squirrelBody, 1, 1]),
  assemble(20, 18, [squirrelTails[1], 10, 1], [squirrelBody, 1, 2], [squirrelFeet, 1, 16]),
];

const BOAR = {
  f: 'wood1', F: 'wood2', d: 'wood0', D: 'ink2', n: 'skin1', N: 'skin2', k: 'ink', e: 'gold2', t: 'paper3', T: 'paper1', m: 'red0',
  l: 'leaf2', L: 'leaf4', i: 'leaf1', j: 'leaf5', r: 'red2', R: 'red3', b: 'red1', K: 'ink3',
};
const boar = (rows) => sprite(rows, BOAR);
const boarBody = boar([
  '.....F................',
  '.....FF..F............',
  '.....FmFfFmFFFFff.....',
  '....FFFFFffFFFFFffff..',
  '....FekFFFfFFFFfffffd.',
  '...FFkkFFFfFFFFffffff.',
  '.nFFFFFFFffFFFffffffd.',
  'nNFFFFFFFfdFFffffffdd.',
  'nkFtFFFffddffffffffd..',
  'nNFtTFffddfffffffffd..',
  'nTmmTffdd.ffffffffdd..',
  '.tffffdd.dffffdddddd..',
]);
const boarLegs = [
  boar(['........FFfd.dd.dfffd.', '........Ffd..dd..fFd..', '........Ffd..dd..Ffd..', '........KKD..DD..KKD..']),
  boar(['.......FFfd..dd.dfffd.', '......FFd...dd...fFdd.', '......Ffd..dd....Fd.dd', '......KKD..DD...KKD.DD']),
];
const bramble = boar([
  '.....j......',
  '..j..iL..j..',
  '..Li.lLl.iL.',
  '.jlLrRllLli.',
  '.iLlbrlLlLrR',
  'iLrRlLiiLlbr',
  'jlbrLliLrRli',
  '.iiiilil.bi.',
]);
const brambleBoar = [
  assemble(24, 20, [boarLegs[0], 1, 15], [boarBody, 1, 4], [bramble, 10, 1]),
  assemble(24, 20, [boarLegs[1], 1, 15], [boarBody, 1, 5], [bramble, 10, 2]),
];

const TURTLE = {
  H: 'paper1', h: 'stone3', m: 'stone2', d: 'stone1', D: 'ink3', k: 'ink', g: 'leaf2', G: 'leaf4', j: 'leaf5',
  s: 'leaf4', S: 'leaf5', a: 'leaf2', u: 'paper2', w: 'paper3', p: 'wood4', q: 'wood3', Q: 'wood2',
};
const turtle = (rows) => sprite(rows, TURTLE);
const stones = turtle([
  '....Hhm....',
  '...hhmmd...',
  '....kkk....',
  '..ppqqqQ...',
  '..pqqqQQ...',
  '...kkkkkk..',
  '.uuHHHHhhmk',
  '.uHHHHhhmmk',
  '..kkkkkkkk.',
]);
const shell = turtle([
  '....mmmmmmdd....',
  '..Ghhhmmmmmmdd..',
  'GjGGhDmmmmDmdgG.',
  '.gGhhDmmmmmDdgGd',
  'HgghDhhmmmmmDddd',
  'hDDDDhmmmmmmDDDD',
  'hhmmDmmmmmmmDddD',
  'hmmmmDmmmmmDdddD',
  'dDDDDDDDDDDDDDD.',
]);
const turtleHead = turtle([
  '.SSS..',
  'SSSSs.',
  'SkwSss',
  'SkkSss',
  'aassss',
  '.ssaa.',
]);
const turtleLegs = [
  turtle(['.SSsa.aa..aa.SSsa.', '.Sssa.aa..aa.Sssaa']),
  turtle(['SSsa..aa.aa.SSsaaa', 'Sssa.aa..aa.Sssa..']),
];
const cairnTurtle = [
  assemble(24, 20, [turtleLegs[0], 4, 17], [turtleHead, 1, 10], [shell, 6, 8], [stones, 8, 1]),
  assemble(24, 20, [turtleLegs[1], 4, 17], [turtleHead, 1, 12], [shell, 6, 8], [stones, 7, 1]),
];

const BEAR = {
  f: 'ink3', F: 'stone1', d: 'ink2', n: 'ink', y: 'gold3', Y: 'gold2', w: 'stone3', W: 'paper1', t: 'paper3', m: 'red1', r: 'rose',
  c: 'blue3', C: 'blue4', b: 'blue2', B: 'blue5',
};
const bear = (rows) => sprite(rows, BEAR);
const bearHead = bear([
  '.FF.......ff.',
  'FFfF.....frfd',
  'FrFFFFFffffrd',
  '.FFFFFFfffffd',
  'FyynFFFnyyffd',
  'FFyyFFFyyfffd',
  'fFWWnnWwffffd',
  'fWWWnnwwwfffd',
  '.Wmmtmmtwffd.',
  '..Wmmmmwffd..',
  '...wwwwddd...',
]);
const bearCloud = [
  bear(['..CC..', '.CBBc.', 'CBcccc', 'cccccb', 'bccbb.']),
  bear(['..CC.....', '.CBBc.CC.', 'CBBcccBBc', 'CcccccBcc', 'cccbccccb', '.bbbbcbb.']),
];
const bearTorso = bear([
  '.ffffffffffffd..',
  'Fffffffffffffdd.',
  'Ffffffyyyffffffd',
  'FffffyyYfffffffd',
  'Fffffyyyyyfffffd',
  'FFffffyyYffffffd',
  'FFfffyyYffffffdd',
  'FFfffyYfffffffdd',
  '.FFffyffffffddd.',
]);
const bearLegs = [
  bear(['.FFfffd..dFfffd.', '.FFfffd..dFfffd.', 'ttFtffd.ttFtffd.']),
  bear(['.FFfffd..dFfffd.', 'ttFtffd..dFfffd.', '........ttFtffd.']),
];
const bearArms = [
  bear(['.FFf', 'FFff', 'FFfd', 'FFfd', 'FFfd', 'tFtd']),
  bear(['t.t.t', 'FffFd', 'FrrFd', 'Fffff', 'Ffffd', '.Fffd', '.Fffd', '.Fffd']),
];
const stormBear = [
  assemble(24, 24, [bearArms[1], 18, 3], [bearLegs[0], 4, 20], [bearTorso, 4, 11], [bearArms[0], 1, 13], [bearCloud[1], 13, 8], [bearCloud[0], 1, 9], [bearHead, 1, 1]),
  assemble(24, 24, [bearArms[1], 18, 5], [bearLegs[1], 4, 20], [bearTorso, 4, 11], [bearArms[0], 1, 11], [bearCloud[1], 13, 9], [bearCloud[0], 1, 8], [bearHead, 1, 2]),
];

/** 있는 그림에서 색만 바꾼다. rules는 [바꿀 곳인지 묻는 함수, 색 짝]이고 먼저 맞는 것을 쓴다. 외곽선은 그대로 둔다. */
function recolor(source, rules) {
  const tables = rules.map(([where, pairs]) => [
    where,
    new Map(Object.entries(pairs).map(([from, to]) => [colorIndex(from), colorIndex(to)])),
  ]);
  const out = new Canvas(source.width, source.height);
  for (let y = 0; y < source.height; y++) {
    for (let x = 0; x < source.width; x++) {
      const color = source.get(x, y);
      if (!color) continue;
      const table = tables.find(([where, map]) => map.has(color) && where(x, y));
      out.set(x, y, table ? table[1].get(color) : color);
    }
  }
  return out;
}
const everywhere = () => true;

/** 저승길을 비추는 도깨비. 살은 푸르고 등에는 옥빛 도깨비불이 들었다. */
const roadGoblin = monsters.lantern_goblin.map((frame, i) =>
  recolor(frame, [
    [(x, y) => x < 8 && y >= 14 + i, { gold1: 'jade2', gold2: 'jade3', gold3: 'blue5', red2: 'jade2' }],
    [everywhere, { plum1: 'blue1', plum2: 'blue2', plum3: 'blue3', straw1: 'red0', straw2: 'red1', straw3: 'red2' }],
  ]),
);

/** 극락의 문을 지키는 돌탑. 옥으로 쌓고 꼭대기와 처마 끝에 금을 입혔다. */
const jadePagoda = monsters.stone_cairn.map((frame) =>
  recolor(frame, [
    [(x, y) => y < 5, { paper1: 'gold3', stone3: 'gold3', stone2: 'gold2', stone1: 'gold1', ink3: 'gold1' }],
    [everywhere, {
      paper1: 'blue5', stone3: 'jade3', stone2: 'jade2', stone1: 'jade1', ink3: 'leaf0',
      leaf2: 'gold1', leaf4: 'gold2', jade2: 'gold2', jade3: 'gold3',
    }],
  ]),
);

/** 하늘의 군사. 흰 갑옷에 금테를 두르고 발밑의 먹구름이 흰 구름이 되었다. */
const cloudSoldier = monsters.storm_warrior.map((frame, i) =>
  recolor(frame, [
    [(x, y) => y >= 18 + i, { blue0: 'blue3', blue1: 'blue3', blue2: 'blue4', blue3: 'blue5', ink2: 'stone3', ink3: 'paper2' }],
    [everywhere, {
      ink2: 'stone3', ink3: 'paper2', stone1: 'paper3', stone2: 'paper3', blue1: 'blue2', blue2: 'blue3',
      wood1: 'gold1', wood2: 'gold2',
    }],
  ]),
);

/** 별 사이를 떠도는 방울. 먹 대신 어두운 보라, 눈은 노랗다. 어두운 땅에 묻히지 않게 가장자리 한 줄을 밝힌다. */
const voidDrop = monsters.ink_drop.map((frame) => {
  const rim = (dx, dy) => (x, y) => frame.get(x + dx, y + dy) === colorIndex('ink') && !frame.get(x + dx * 2, y + dy * 2);
  const [left, top, right] = [rim(-1, 0), rim(0, -1), rim(1, 0)];
  return recolor(frame, [
    [(x, y) => left(x, y) || top(x, y), { blue0: 'plum2', blue1: 'plum3', blue2: 'plum3' }],
    [right, { blue0: 'plum2', ink2: 'plum1', blue1: 'plum2' }],
    [everywhere, { blue0: 'plum0', blue1: 'plum2', blue2: 'plum3', blue4: 'blue5', paper3: 'gold3', red1: 'gold1' }],
  ]);
});

export const beasts = {
  ink_rabbit: inkRabbit,
  acorn_squirrel: acornSquirrel,
  bramble_boar: brambleBoar,
  cairn_turtle: cairnTurtle,
  storm_bear: stormBear,
  road_goblin: roadGoblin,
  jade_pagoda: jadePagoda,
  cloud_soldier: cloudSoldier,
  void_drop: voidDrop,
};
