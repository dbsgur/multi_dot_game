import { colorIndex } from '../../palette.mjs';
import { Canvas, outlinedSprite, sprite } from '../../lib/canvas.mjs';
import { foliage } from '../../lib/shading.mjs';
import { props } from '../props.mjs';

const tall = () => new Canvas(24, 32);

// ── 동양 ──────────────────────────────────────────────

const REED = { l: 'leaf5', m: 'leaf4', d: 'leaf3', D: 'leaf2' };
// 마디에서 갈라져 나온 좁은 잎 셋. 한 묶음마다 테를 둘러 줄기와 겹쳐도 뭉개지지 않게 한다.
const SPRAY = {
  right: outlinedSprite(['....lll', '..llmd.', 'lmmd...', 'dlmmm..', '.dlmmml', '.lm..dd', '..md...', '...d...'], REED, 'leaf0'),
  rightDown: outlinedSprite(['lm....', 'dlmm..', '.ddlml', '.lm.dd', '.dm...', '..d...'], REED, 'leaf0'),
};
SPRAY.left = SPRAY.right.flipX();
SPRAY.leftDown = SPRAY.rightDown.flipX();

/** 마디진 대나무 줄기. lean은 꼭대기가 옆으로 기우는 칸 수. */
function cane(canvas, x, top, lean, joint) {
  const stalk = tall();
  for (let y = top; y < 31; y++) {
    const at = x + Math.round(lean * ((31 - y) / 31) ** 1.6);
    const node = (y + joint) % 6;
    const [l, m, d] = node === 0 ? ['paper1', 'leaf5', 'leaf4'] : node === 1 ? ['leaf2', 'leaf1', 'leaf1'] : ['leaf5', 'leaf4', 'leaf2'];
    stalk.set(at, y, l).set(at + 1, y, m).set(at + 2, y, d);
  }
  canvas.blit(stalk.outline('leaf0'));
}

function bambooClump(parts) {
  const canvas = tall();
  for (const [kind, ...args] of parts) {
    if (kind === 'cane') cane(canvas, ...args);
    else canvas.blit(SPRAY[kind], ...args);
  }
  return canvas;
}
const SHOOT = outlinedSprite(['..l..', '.lm..', '.lmd.', '.lDd.', 'lmmDd', 'lDmmd', 'lmDmd'], REED, 'leaf0');
const bamboo = [
  bambooClump([
    ['left', 8, 0], ['cane', 17, 5, 1, 3], ['right', 16, 2], ['leftDown', 12, 8], ['rightDown', 17, 16],
    ['cane', 4, 8, -1, 5], ['left', -1, 6], ['rightDown', 4, 12], ['leftDown', -1, 18],
    ['cane', 10, 1, 0, 0], ['right', 11, 0], ['left', 3, 3],
  ]),
  bambooClump([
    ['cane', 6, 3, -2, 2], ['left', -1, 1], ['rightDown', 5, 5], ['leftDown', -1, 13],
    ['cane', 15, 0, 1, 4], ['right', 16, 3], ['left', 9, 1], ['rightDown', 17, 13], ['leftDown', 9, 11],
  ]).blit(SHOOT, 9, 23),
];

const BARK = { k: 'ink2', d: 'wood0', m: 'wood1', l: 'wood2', h: 'wood3' };
const PLUM_TRUNK = [
  '...................d....',
  '....d..............m....',
  '....md............dm....',
  '.....md...........md....',
  '.....dmd....d....dm.....',
  '......dmd...md..dmd.....',
  '.......dmd..dm.dmd......',
  '..ddd...dmd..dmmd.......',
  '....mmdd.dmmdmmd........',
  '......dmmddmmmd...dd....',
  '........dmmmmmd.dmd.....',
  '..........dmmmmmmd......',
  '..........lmmmmd........',
  '.........lmmmmd.........',
  '........lhmmmd..........',
  '........lmmmd...........',
  '........lmmmd...........',
  '.........lmmmd..........',
  '.........lhmmdd.........',
  '..........lmmmdd........',
  '..........lmmmmdk.......',
  '...........lmdmmdk......',
  '...........lmddmdk......',
  '...........lmmmmdk......',
  '..........lhmmmddk......',
  '.........lmmmmmddk......',
  '........lmmmdmmddk......',
  '.......lmmddlmmdddk.....',
  '......lmd..lmd..mdd.....',
];
const BLOSSOM = { r: 'rose', w: 'paper3', c: 'red2', d: 'plum3', R: 'red3' };
const PLUM_FLOWER = sprite(['.ww.', 'wrrw', 'rcrr', '.rd.'], BLOSSOM);
const PLUM_SMALL = sprite(['.w.', 'wcr', '.r.'], BLOSSOM);
const PLUM_BUD = sprite(['c'], BLOSSOM);
const PLUM_BLOOM = [
  [PLUM_BUD, [[5, 14], [15, 1], [21, 14], [1, 13], [17, 11], [12, 12]]],
  [PLUM_SMALL, [[6, 2], [13, 3], [21, 2], [4, 11], [9, 10], [15, 4], [1, 5]]],
  [PLUM_FLOWER, [[2, 2], [6, 6], [0, 8], [9, 3], [17, 1], [13, 7], [19, 5], [19, 10]]],
];
/** 묵은 가지에 잎 없이 꽃만 핀 매화. 뒤집은 것도 빛은 왼쪽에서 받는다. */
function plumTree(flipped) {
  const rows = flipped ? PLUM_TRUNK.map((row) => [...row].reverse().join('')) : PLUM_TRUNK;
  const canvas = tall().map(rows, flipped ? { ...BARK, k: 'wood2', d: 'wood2', l: 'wood0', h: 'wood0' } : BARK, 0, 2);
  for (const [flower, spots] of PLUM_BLOOM) {
    for (const [x, y] of spots) canvas.blit(flower, flipped ? 24 - flower.width - x : x, y);
  }
  return canvas.outline('ink2');
}

const MAPLE_RAMP = ['red0', 'red0', 'red1', 'red2', 'red2', 'red3'];
const MAPLE = { r: 'red1', R: 'red2', H: 'red3' };
const MAPLE_LEAF = sprite(['R.R', '.H.', 'R.R'], MAPLE);
const MAPLE_TIP = sprite(['.H.', 'HRr', '.r.'], MAPLE);
/** 가지가 넓게 벌어져 잎이 층을 이룬 단풍나무. 가장자리마다 잎 끝이 뾰족하게 튀어나온다. */
function maple(tiers, tips, seed) {
  const canvas = tall().map(
    [
      'm..........d',
      'lm.......md.',
      '.lm..d..md..',
      '..lm.md.d...',
      '...lmmdmd...',
      '....lmmd....',
      '....lmmd....',
      '.....lmd....',
      '.....lmd....',
      '.....lmmd...',
      '.....lmmd...',
      '....lmmmd...',
      '....lmmmdd..',
      '...lmd.lmd..',
    ],
    { l: 'wood3', m: 'wood1', d: 'wood0' },
    6,
    17,
  );
  tiers.forEach((tier, i) => foliage(canvas, tier, MAPLE_RAMP, { seed: seed + i, exposure: 0.03 }));
  for (const [x, y] of tips) canvas.blit(MAPLE_TIP, x, y);
  return canvas.outline('red0').blit(MAPLE_LEAF, 2, 28).blit(MAPLE_LEAF, 19, 27);
}

const LANTERN_STONE = { h: 'paper1', l: 'stone3', m: 'stone2', d: 'stone1', k: 'ink3', y: 'gold1', g: 'gold2', G: 'gold3', e: 'leaf3', E: 'leaf2' };
/** 절 마당의 석등. 불집에 불이 들어 있다. */
const stoneLantern = tall()
  .map(
    [
      '..........lm..........',
      '.........hlmd.........',
      '.........lmmd.........',
      '..........md..........',
      '........hlmmdd........',
      '......hhlmmmmddd......',
      '....hhllmmmmmmmddd....',
      'h.hhllmmmmmmmmmmddd.d.',
      'lhllmmmmmmmmmmmmdddddd',
      '.dddddkkkkkkkkkkkkddd.',
      '......hlkkkkkkmd......',
      '......hlkgGgykmd......',
      '......hlkGGggkmd......',
      '......hlkgGgykmd......',
      '......hlkyggykmd......',
      '......hlkkkkkkmd......',
      '....hhlmlmmlmmdmdd....',
      '....lmmlmmlmmdmmdd....',
      '.....ddmmmmmmmddd.....',
      '........hlmmdd........',
      '........hlmmdd........',
      '........hlmmdd........',
      '........hlmmdd........',
      '........elmmdd........',
      '......hhEemmmddd......',
      '....hhlmlmmlmmdmdd....',
      '....lmmlmmlmmdmmdd....',
      '...hhhllmmmmmmmdddd...',
      '...lmmmmmmmmmmmdddd...',
    ],
    LANTERN_STONE,
    1,
    2,
  )
  .outline('ink2');

// ── 서양 ──────────────────────────────────────────────

/** 홈이 팬 돌기둥의 몸. 왼쪽이 밝다. */
function shaft(canvas, left, top, bottom, [h, l, m, d]) {
  for (let y = top; y <= bottom; y++) {
    [h, l, d, l, m, d, m, m, d, d].forEach((color, i) => canvas.set(left + i, y, color));
  }
  return canvas;
}
const GREY = ['paper1', 'stone3', 'stone2', 'stone1'];
const CAPITAL = { h: 'paper1', l: 'stone3', m: 'stone2', d: 'stone1', k: 'ink3', e: 'leaf3', E: 'leaf2', g: 'leaf4' };
const pillar = shaft(tall(), 7, 7, 26, GREY)
  .map(['hhhhhhhhhhhhhhl', 'lmmmmmmmmmmmmdd', '.kddddddddddkk.', '..hllmmmmmddd..', '...lmmmmmddd...', '..kdkkddkkkdk..'], CAPITAL, 5, 1)
  .map(['..hhllmmmmdd..', '.lmmmmmmmmmdd.', 'hhhhhhhhhhhhhl', 'lmmmmmmmmmmmdd'], CAPITAL, 5, 27)
  .map(['.eg', '.Ee', 'eg.', 'Ee.', '.eg', '.Ee', 'eg.', 'Eeg', '.Ee'], CAPITAL, 14, 14)
  .outline('ink2');

const brokenPillar = shaft(tall(), 3, 17, 26, GREY)
  .map(
    [
      '....h......',
      '...hl......',
      '...hld...h.',
      '..hlldl..lm',
      '..hldlmd.md',
      '.hhldlmdmmd',
    ],
    CAPITAL,
    2,
    11,
  )
  .map(['.hhllmmmmdd.', 'lmmmmmmmmmdd', 'hhhhhhhhhhhl', 'lmmmmmmmmmdd'], CAPITAL, 2, 27)
  .map(['...hhhhhh', '..hllllml', '.hhhlmmml', 'hlllhdddd', 'hlmmhmmml', 'hlmmhdddd', '.hhhmmmdd', '..kddddd.'], CAPITAL, 14, 23)
  .map(['e.', 'Ee', '.E'], CAPITAL, 3, 24)
  .outline('ink2');

const CLOTH = { r: 'red1', R: 'red2', H: 'red3', d: 'red0', g: 'gold2', G: 'gold3', y: 'gold1', w: 'wood3', W: 'wood4', k: 'wood1', s: 'stone2', S: 'stone3', t: 'stone1' };
/** 성벽 앞에 세운 긴 깃발. */
const banner = tall()
  .map(
    [
      '........Gg........',
      '.......Gggy.......',
      '........gy........',
      'gwWWWWWWWWWWWWwwky',
      'yRRRrRRHRRrrRRrrdy',
      '.RHRrRRHRRrrRRrrd.',
      '.gGgygGGggyyggyyd.',
      '.RHRrRRHRRrrRRrrd.',
      '.RHRrRRGRRrgRRrrd.',
      '.RHgrRGGgRgyrgrrd.',
      '.RHggRgGgggyggrrd.',
      '.RHgggGGgggyygrrd.',
      '.RHRgGgGgggygRrrd.',
      '.RHRgggggggyyRrrd.',
      '.RHRrRRHRRrrRRrrd.',
      '.RHRyggGggyyyRrrd.',
      '.RHRrRRHRRrrRRrrd.',
      '.RHRrRRHRRrrRRrrd.',
      '.RHRrRRHRRrrRRrrd.',
      '.gGgygGgggyyggyyd.',
      '.RHRrRRd.drrRRrrd.',
      '.RHRrRd...drRRrrd.',
      '.RHRrd.wk..drRrrd.',
      '.RRrd..wk...drrrd.',
      '.Rrd...wk....drrd.',
      '.rd....wk.....drd.',
      '.......wk.........',
      '.....SSsstt.......',
      '....SssssSttt.....',
    ],
    CLOTH,
    3,
    2,
  )
  .outline('ink2');

/**
 * 모난 바위 봉우리 하나. peak에서 foot([왼, 능선, 오른] x)까지 층지며 벌어지고,
 * 능선 왼쪽은 빛을, 오른쪽은 그늘을 받는다.
 */
function crag(canvas, [px, py], [left, ridge, right], base, [h, l, m, d, k]) {
  const rock = new Canvas(canvas.width, canvas.height);
  const at = (to, t) => Math.round(px + (to - px) * t);
  for (let y = py; y <= base; y++) {
    const down = (y - py) / (base - py);
    // 세 줄마다 한 번에 벌어져 옆선이 계단처럼 깨진다.
    const ledge = Math.min(1, (y - py - ((y - py) % 3 === 1 ? 1 : 0)) / (base - py));
    const [x0, x1, x2] = [at(left, ledge), at(ridge, down) + (y % 5 === 3 ? 1 : 0), at(right, ledge)];
    for (let x = x0; x <= x2; x++) {
      const lit = x < x1;
      const color = x === x0 && lit ? h : lit ? (x1 - x <= (x1 - x0) * 0.45 ? m : l) : x === x1 ? m : x > x2 - 1 - (y - py) / 14 ? k : d;
      rock.set(x, y, color);
    }
  }
  canvas.blit(rock.outline('wood0'));
}

const BROWN_ROCK = ['wood5', 'wood3', 'wood2', 'wood1', 'wood0'];
const CRACK = { k: 'wood0', d: 'wood1' };
const cragSpires = [
  [[[17, 11], [12, 18, 22], 29], [[5, 13], [1, 5, 10], 29], [[11, 1], [4, 11, 19], 30]],
  [[[7, 7], [1, 7, 13], 29], [[19, 16], [14, 19, 22], 30], [[14, 4], [8, 15, 20], 28], [[8, 19], [3, 9, 14], 30]],
].map((peaks, i) => {
  const canvas = tall();
  for (const [peak, foot, base] of peaks) crag(canvas, peak, foot, base, BROWN_ROCK);
  return i === 0
    ? canvas.map(['k..', '.k.', '.kk'], CRACK, 8, 19).map(['.d', 'd.', 'd.'], CRACK, 14, 14)
    : canvas.map(['.k', 'k.', 'k.'], CRACK, 5, 14).map(['k.', '.k', '.k'], CRACK, 15, 12);
});

// ── 천국 ──────────────────────────────────────────────

const GILT = { p: 'paper3', P: 'paper2', w: 'paper1', s: 'stone3', g: 'gold2', G: 'gold3', y: 'gold1', b: 'blue5', B: 'blue4', k: 'stone2' };
/** 구름을 딛고 선 흰 기둥. 머리의 소용돌이와 띠가 금빛이다. */
const whitePillar = shaft(tall(), 7, 7, 27, ['paper3', 'paper2', 'paper1', 'stone3'])
  .map(
    ['.pppppppppppppp.', 'pPPPPPPPPPPPPPww', '.GGggggggggggyy.', 'GgygpPPPPPPwGgyy', 'gGgypPPPPPwwgGgy', '.gy.GGggggyy.gy.'],
    GILT,
    4,
    1,
  )
  .map(['GGgggggyyy'], GILT, 7, 24)
  .map(
    ['....ppp...ppp.....', '..ppppppppppppp...', '.pppppppppppppppp.', 'pppppbpppppbpppppb', 'bpppb.bpppb.bpppbB', '.bbbB..bbbB..bbbB.'],
    GILT,
    3,
    25,
  )
  .outline('ink3');

/** 사람 키만 한 구름 덩이. 둥근 혹마다 위는 희고 아래는 푸르스름하다. */
function cloudHeap(lumps) {
  const canvas = tall();
  for (const [cx, cy, r] of lumps) {
    for (let y = Math.floor(cy - r); y <= cy + r; y++) {
      for (let x = Math.floor(cx - r); x <= cx + r; x++) {
        const [nx, ny] = [(x - cx) / r, (y - cy) / r];
        const d = nx * nx + ny * ny;
        if (d > 1.02) continue;
        const depth = ny * 0.8 + nx * 0.45;
        canvas.set(x, y, depth < 0.12 ? 'paper3' : depth < 0.52 ? 'blue5' : depth < 0.8 ? 'blue4' : 'blue3');
      }
    }
  }
  return canvas.outline('blue2');
}
const cloudPuffs = [
  [[13.5, 13, 5.4], [7, 17, 4.8], [18.5, 19, 4.4], [12, 20, 5.2], [3.8, 23.5, 3], [20, 25, 3], [8.5, 25, 4.6], [15.5, 26, 4.2]],
  [[8.5, 16, 5], [15.5, 18.5, 5.2], [4.4, 21.5, 3.6], [20, 24, 3.2], [10.5, 23, 4.6], [5.5, 26.5, 3.4], [15.5, 26, 4]],
].map(cloudHeap);

/** 금빛 대문의 기둥 하나와, 거기 달려 앞으로 열린 창살 문짝. 문짝이 왼쪽과 오른쪽에 달린 두 장이 한 짝이다. */
const GATE_POST = [
  '...GGgg...',
  '..GpGggy..',
  '..GGGggy..',
  '..Ggggyy..',
  '...ggyy...',
  '..yyyyyy..',
  'GGGGGggggy',
  'yyyyyyyydd',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.GGGggggy.',
  '.ggyyyydd.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  '.GGGggggy.',
  '.ggyyyydd.',
  '.pPPPPwws.',
  '.pPPPPwws.',
  'pppPPPPwws',
  'pPPPwwwwss',
  'pwwwwwssss',
];
/** 문짝. 기둥에서 멀어질수록 앞으로 나와 한 칸씩 내려앉는다. */
function gateLeaf(canvas, hinge, away) {
  for (let i = 0; i < 9; i++) {
    const [x, drop] = [hinge + away * i, i >> 1];
    const [top, bottom] = [8 + drop, 26 + drop];
    if (i % 3 !== 0) for (let y = top; y <= bottom; y++) canvas.set(x, y, i % 3 === 1 ? 'gold2' : 'wood1');
    if (i % 3 === 1) canvas.set(x, top - 1, 'gold3').set(x, top - 2, 'gold3');
    for (const y of [top + 1, top + 10, bottom - 1]) canvas.set(x, y, 'gold3').set(x, y + 1, 'gold1');
    canvas.set(x, bottom + 1, 'wood1');
  }
  return canvas;
}
const GATE_GILT = { ...GILT, d: 'wood2' };
const goldGate = [-1, 1].map((away) => {
  const left = away < 0 ? 8 : 4;
  return gateLeaf(tall(), away < 0 ? left : left + 11, away).blit(outlinedSprite(GATE_POST, GATE_GILT, 'wood1'), left, 1);
});

// ── 극락 ──────────────────────────────────────────────

const BODHI_RAMP = ['wood2', 'gold1', 'gold1', 'gold2', 'gold2', 'gold3', 'paper3'];
const BODHI_LEAF = { G: 'gold3', g: 'gold2', y: 'gold1' };
const HEART = sprite(['G.g', 'GGg', 'ggy', '.y.'], BODHI_LEAF);
const STRAND = sprite(['.y.', '.g.', 'G.g', 'GGg', '.y.'], BODHI_LEAF);
/** 넓게 드리운 금빛 보리수. 심장 꼴 잎이 처마처럼 늘어진다. */
function bodhi(blobs, hearts, strands, seed) {
  const canvas = tall().map(
    [
      '..d..lmd..d...',
      '..dd.lmd.md...',
      '...ddlmmdd....',
      '....llmmd.....',
      '....lmdmd.....',
      '....lmdmd.....',
      '....lmmmd.....',
      '....lmdmdd....',
      '...llmdmmd....',
      '..lmmdmmdmd...',
      '.lmd.lmd.dmdd.',
      'lm..lmd...d.md',
    ],
    { l: 'wood4', m: 'wood3', d: 'wood1' },
    5,
    19,
  );
  foliage(canvas, blobs, BODHI_RAMP, { seed, exposure: -0.08 });
  for (const [x, y] of hearts) canvas.blit(HEART, x, y);
  for (const [x, y] of strands) canvas.blit(STRAND, x, y);
  return canvas.outline('wood1');
}

const LOTUS = { r: 'rose', R: 'red3', d: 'red2', w: 'paper3', p: 'paper2', g: 'gold2', G: 'gold3', y: 'gold1', j: 'jade2', J: 'jade3', i: 'jade1', m: 'wood2', l: 'wood3', k: 'wood1', s: 'stone3', S: 'stone2', t: 'stone1' };
/** 활짝 핀 연꽃 등. 꽃잎 속에 불이 들었다. */
const lotusLantern = tall()
  .map(
    [
      '..........w...........',
      '.........wwr..........',
      '.....w..wwwrr..w......',
      '....wwr.wwwrr.wrr.....',
      '....wwrwwGGrrwwrr.....',
      '.w..wwrwGGGGrwrrR..r..',
      '.wwrwwrwGwwGrwrrR.rR..',
      '.wwwrwrwGwwGrwrRrrrR..',
      '..wwrrwrGGGGrwRrrrR...',
      '..wwwrrwrGgrwrRrrRR...',
      '...wwwrrwrrwrRrrRd....',
      '....rrrRrrrrRrrRd.....',
      '..jJJJjjrRRRdjjjjii...',
      '....jjJjjjjjjjiii.....',
      '.......ygggyi.........',
      '........lmk...........',
      '......g.lmk.g.........',
      '......dglmkgd.........',
      '......d.lmk.d.........',
      '........lmk...........',
      '........lmk...........',
      '........lmk...........',
      '........lmk...........',
      '........lmk...........',
      '........lmk...........',
      '......ssSSStt.........',
      '.....sSSSSSSttt.......',
      '.....SSSSSttttt.......',
    ],
    LOTUS,
    2,
    3,
  )
  .outline('ink2');

// ── 서양지옥 ───────────────────────────────────────────

const EMBER = { h: 'red2', l: 'red1', m: 'red0', d: 'plum0', k: 'ink2', e: 'red3', g: 'gold2', G: 'gold3' };
const charredTrees = [
  [
    '...l....................',
    '...lm..........l........',
    '....l.....h....lm.......',
    '....lm....l.....l....l..',
    'l....l....lm...lm...lm..',
    '.l...hm....l...l....l...',
    '.lm...l....lm.lm...lm...',
    '..lm..hm...hl.l...lm....',
    '...lm..lm...lmm..lm.....',
    '....hm.hlm..hmm.lm..l...',
    '.....hlmhlm.hmmlm..lm...',
    '......hlmhlmhmmm.lmm....',
    '.......hlmmlmmmlmm......',
    '........hllmmmmmm.......',
    '.........hlgmmmd........',
    '.........hlgemmd........',
    '.........hlmgemd........',
    '..l......hlmegmd........',
    '..lm.....hlmmemd........',
    '...lm...hlmmemmd........',
    '....lmhhlmmgemmd...l....',
    '.....llllmmGgmmd..lm....',
    '......mmmmegGemmdlm.....',
    '.........hlegmmmmm......',
    '.........hlmemmmd.......',
    '.........hlmegmmd.......',
    '........hllmmemmmd......',
    '........hlmmmgmmmd......',
    '.......hllmmegmmmmd.....',
    '......hlmlmmmemdmmmd....',
    '.....hlm.hlm.mmd..mmd...',
  ],
  [
    '........................',
    '...................l....',
    '......h...........lm....',
    '......hm..........l.....',
    '.......l....l....lm..l..',
    '..l....hm...lm...l..lm..',
    '..lm....l....l..lm..l...',
    '...l....hm...hm.l..lm...',
    '...lm....l....l.lm.l....',
    'l...lm...hm...hmmmlm....',
    'lm...hm...hl..hlmmm.....',
    '.lm...hl...hlhlmmm......',
    '..lmm..hlm..hllmm.......',
    '....hlm.hllhllmm........',
    '......hlmhllgmm.........',
    '........hhlgemm.........',
    '.........hlmgemd........',
    '..........hlmgmd....l...',
    '..........hlmemmd..lm...',
    '..........hlmmgmd.lm....',
    '.........hlmmegmmlm.....',
    '.........hlmegGmmm......',
    '........hlmmeGgmd.......',
    '........hlmmegmmd.......',
    '........hlmmmemmd.......',
    '.......hllmmegmmd.......',
    '.......hlmmmmgmmmd......',
    '......hllmmmegmmmd......',
    '.....hllmmmmmemmmmd.....',
    '....hlmmhlmmmgmdmmmd....',
    '...hlm..hlm..mmd..mmd...',
  ],
].map((rows) => sprite([...rows, '........................'], EMBER).outline('ink'));

/** points를 지나는 매끈한 곡선 위의 점들. */
function curve(points) {
  const path = [];
  for (let i = 0; i < points.length - 1; i++) {
    const [a, b, c, d] = [points[Math.max(0, i - 1)], points[i], points[i + 1], points[Math.min(points.length - 1, i + 2)]];
    for (let t = 0; t < 1; t += 0.05) {
      path.push([0, 1].map((k) => 0.5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * t * t + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * t ** 3)));
    }
  }
  return path;
}

/** 휘어 오른 검은 가시 하나. 끝으로 갈수록 뾰족하고 달아오른 빛이 돈다. */
function thorn(canvas, points, thick) {
  const spike = tall();
  const path = curve(points);
  for (const [grow, lift, color] of [[0, 0, 'ink2'], [-0.6, 0.5, 'ink3'], [-1.3, 1, 'stone1'], [-2, 1.6, 'stone2']]) {
    path.forEach(([x, y], i) => {
      const r = 0.5 + thick * (1 - i / path.length) + grow;
      if (r > 0.3 || grow === 0) spike.ellipse(Math.round(x - lift), y, Math.max(0.5, r), Math.max(0.5, r), color);
    });
  }
  path.slice(-13).forEach(([x, y], i) => {
    for (let dx = -2; dx <= 2; dx++) {
      const at = [Math.round(x) + dx, Math.round(y)];
      if (spike.get(...at)) spike.set(...at, i > 8 ? 'red3' : dx < 0 ? 'red2' : 'red1');
    }
  });
  canvas.blit(spike.outline('ink'));
}
const thornRock = tall();
for (const args of [
  [[[15, 30], [18, 22], [17, 13], [20, 5]], 3],
  [[[9, 30], [6, 23], [7, 15], [3, 8]], 3],
  [[[19, 30], [21, 26], [20, 21], [23, 15]], 2],
  [[[5, 30], [3, 26], [4, 22], [0, 17]], 2],
  [[[12, 30], [11, 20], [13, 10], [10, 1]], 3.8],
  [[[16, 31], [15, 27], [16, 24], [18, 20]], 1.8],
  [[[8, 31], [9, 28], [8, 25], [6, 22]], 1.8],
]) thorn(thornRock, ...args);

const IRON = { h: 'stone3', l: 'stone2', m: 'stone1', d: 'ink3' };
/** 끝이 창날인 쇠 울타리. 가로대가 칸 양 끝까지 닿아 옆 칸과 이어진다. */
const ironFence = new Canvas(16, 24)
  .map(
    [
      '...h............',
      '...h.......h....',
      '..hlm......h....',
      '..hlm.....hlm...',
      '..hlm.....hlm...',
      '.m.l.m....hlm...',
      '..mmm....m.l.m..',
      '...lm.....mmm...',
      '...lm..h...lm...',
      'hhhlmhhhhhhlmhhh',
      'mmmlmmmlmmmlmmmm',
      '...lm..m...lm...',
      '...lm..m...lm...',
      '...lm..m...lm...',
      '...lm..m...lm...',
      '...lm..m...lm...',
      'hhhlmhhhhhhlmhhh',
      'mmmlmmmmmmmlmmmm',
      '...lm......lm...',
      '...lm......lm...',
      '...lm......lm...',
      '...lm......lm...',
      '..lmmd....lmmd..',
    ],
    IRON,
  )
  .outline('ink');

// ── 동양지옥 ───────────────────────────────────────────

/** 칼날 하나. 손잡이 쪽 (x0, y0)에서 끝 (x1, y1)까지. 왼쪽 위 날이 밝다. */
function blade(canvas, x0, y0, x1, y1) {
  const steep = Math.abs(y1 - y0) >= Math.abs(x1 - x0);
  const steps = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0));
  for (let i = 0; i <= steps; i++) {
    const [x, y] = [Math.round(x0 + ((x1 - x0) * i) / steps), Math.round(y0 + ((y1 - y0) * i) / steps)];
    canvas.set(x, y, 'paper3');
    if (i === steps) continue;
    const [dx, dy] = steep ? [1, 0] : [0, 1];
    canvas.set(x + dx, y + dy, 'blue4');
    if (i < steps - 1) canvas.set(x + dx * 2, y + dy * 2, 'blue3');
  }
}
const swordTrees = [
  [[10, 10, 10, 0], [5, 11, 2, 3], [15, 11, 19, 3], [4, 17, 0, 12], [18, 17, 22, 11], [14, 8, 15, 2], [7, 8, 6, 2]],
].map((blades) => {
  const canvas = tall();
  const wood = { h: 'stone2', l: 'stone1', m: 'ink3', d: 'ink2', r: 'red1' };
  const trunk = sprite(
    [
      '..l...lm...l..',
      '.lm...lm..lm..',
      '..lm..lm.lm...',
      'l..lm.lmlm...l',
      'lm..lmlmmd..lm',
      '.lm..lmmd..lm.',
      '..lmmlmmdllm..',
      '...llmmmmmm...',
      '.....hlmmd....',
      '.....hlmmd....',
      '......hlmmd...',
      '......hlmmd...',
      '.....hlmmmd...',
      '.....hlmmmd...',
      '.....hlmmmdd..',
      '....hlmmmmmd..',
      '...hlmmlmmmmd.',
      '..hlm.hlm.dmmd',
    ],
    wood,
  );
  canvas.blit(trunk, 5, 13).outline('ink');
  for (const [x0, y0, x1, y1] of blades) {
    const sword = tall();
    blade(sword, x0, y0, x1, y1);
    canvas.blit(sword.outline('ink'));
    canvas.set(x0, y0 + 1, 'gold2').set(x0 + 1, y0 + 1, 'gold1').set(x0 + 2, y0 + 1, 'gold1').set(x0 - 1, y0 + 1, 'gold2');
  }
  return canvas;
});

const WISP = { w: 'paper3', b: 'blue5', B: 'blue4', j: 'jade3', J: 'jade2', i: 'jade1', k: 'ink2', l: 'wood3', m: 'wood2', d: 'wood1', D: 'wood0', r: 'red1' };
/** 굽은 장대에 매단 등. 옥빛 혼불이 타고, 하나는 곁을 떠돈다. */
const wispLantern = tall()
  .map(
    [
      '....llmd............',
      '..llmmddmm..........',
      '.lmd....dmmd........',
      '.lm.......dmd.......',
      '..k........lmd......',
      '..k........lmd......',
      'kkkkk.......lmd.....',
      'mmmmmk......lmd.....',
      'jbbbjJk.....lmd.....',
      'bwwbbjJ....lmd......',
      'wwJwbjJ....lmd......',
      'wJjJwjJ....lmd......',
      'wjwjwjJ....lmd......',
      'bwwwbjJ.....lmd.....',
      'jbwbjJk.....lmd.....',
      'mmmmmk......lmd.....',
      'kkkkk.......lmd.....',
      '..r.........lmd.....',
      '..r........lmd......',
      '.r.r.......lmd......',
      '...........lmd......',
      '...........lmd......',
      '...........lmmd.....',
      '..........llmmd.....',
      '.........lmmdmmd....',
      '........lmd.dD.dd...',
    ],
    WISP,
    1,
    5,
  )
  .outline('ink')
  .blit(outlinedSprite(['...j..', '..jj..', '.jb.j.', '.bwbj.', 'jwwwbj', 'jbwwbJ', '.jbbJ.'], WISP, 'jade1'), 14, 0);

// ── 우주 ──────────────────────────────────────────────

/** 여섯모 수정 하나. 꼭대기가 비스듬히 깎였고 tilt만큼 기운다. */
function prism(canvas, x, top, width, bottom, tilt, [w, h, l, m, d]) {
  const gem = tall();
  const [left, right] = [Math.ceil(width * 0.35), Math.ceil(width * 0.7)];
  for (let y = top; y <= bottom; y++) {
    const shift = Math.round((tilt * (bottom - y)) / (bottom - top));
    const cap = y - top;
    for (let i = 0; i < width; i++) {
      const open = Math.max(0, Math.abs(i - left) - (i < left ? 0 : 0)) <= cap * 1.2;
      if (!open) continue;
      const facet = i === 0 ? h : i < left ? l : i === left ? w : i < right ? h : i < width - 1 ? m : d;
      const crown = cap < width * 0.7 && i > left ? (i < right ? l : m) : facet;
      gem.set(x + i + shift, y, crown);
    }
  }
  canvas.blit(gem.outline('ink'));
}
const VIOLET = ['paper3', 'blue5', 'plum3', 'plum2', 'plum1'];
const crystals = [
  [[15, 9, 6, 29, 3], [2, 13, 6, 29, -2], [8, 2, 8, 30, 0], [4, 21, 5, 30, -2], [15, 22, 5, 30, 2]],
  [[3, 6, 7, 29, -1], [13, 13, 7, 30, 3], [9, 19, 6, 30, 0], [2, 24, 4, 30, -1]],
].map((prisms) => {
  const canvas = tall();
  for (const args of prisms) prism(canvas, ...args, VIOLET);
  return canvas;
});

/** 땅을 뚫고 나온 촉수 하나. points를 따라 굵기가 줄고, suckers 쪽 옆구리에 빨판이 줄지어 있다. */
function tentacle(canvas, points, thick, suckers) {
  const limb = tall();
  const path = curve(points);
  const radius = (i) => 0.75 + thick * (1 - i / path.length) ** 0.8;
  for (const [grow, color] of [[0, 'jade1'], [-0.7, 'jade2'], [-1.7, 'jade3']]) {
    path.forEach(([x, y], i) => {
      const r = radius(i) + grow;
      if (r <= 0.3) return;
      const lift = grow === 0 ? 0 : grow === -0.7 ? 0.35 : 0.9;
      limb.ellipse(x - lift, y - lift * 0.4, r, r, color);
    });
  }
  let walked = 0;
  path.forEach(([x, y], i) => {
    if (i === 0) return;
    const [px, py] = path[i - 1];
    walked += Math.hypot(x - px, y - py);
    if (walked < 3.2 || radius(i) < 1.3) return;
    walked = 0;
    const length = Math.hypot(x - px, y - py) || 1;
    const [nx, ny] = [(-(y - py) / length) * suckers, ((x - px) / length) * suckers];
    const at = [Math.round(x + nx * (radius(i) - 1)), Math.round(y + ny * (radius(i) - 1))];
    limb.set(...at, 'rose').set(at[0], at[1] + 1, 'plum1');
  });
  canvas.blit(limb.outline('ink'));
}
const BURST = { h: 'plum3', l: 'plum2', m: 'plum1', d: 'plum0', k: 'ink' };
const tentacles = [
  [
    [[[18, 30], [20, 24], [18, 19], [21, 15], [20, 12]], 2, 1],
    [[[5, 30], [3, 25], [5, 20], [3, 17]], 1.8, -1],
    [[[11, 30], [13, 23], [9, 16], [11, 8], [16, 5], [18, 8], [15, 10]], 3.2, 1],
  ],
  [
    [[[8, 30], [6, 22], [9, 15], [5, 9], [2, 9], [3, 12]], 2.7, -1],
    [[[16, 30], [18, 23], [14, 16], [17, 9], [21, 7], [21, 11]], 2.8, 1],
    [[[12, 30], [12, 26], [10, 22], [12, 20]], 1.6, 1],
  ],
].map((limbs) => {
  const canvas = tall();
  for (const [points, thick, side] of limbs) tentacle(canvas, points, thick, side);
  return canvas.map(['..h......h......l...', '.hlm.hl.hlm.hl.llm..', 'hllmmllmllmmllmlmmd.', '.dmmdmmmdmmmdmmddd..'], BURST, 2, 28);
});

const SUNK = { h: 'leaf5', l: 'leaf4', m: 'leaf3', d: 'leaf2', D: 'leaf1', k: 'leaf0', j: 'jade3', J: 'jade2', i: 'jade1' };
/** 한쪽으로 기운 채 꼭대기가 부서진 탑. 외눈 같은 창과 어긋난 문에서 옥빛이 샌다. */
const ruinedSpire = tall()
  .map(
    [
      '............hl........',
      '...........hlm........',
      '...........hlmd....h..',
      '..........hlmmd...hld.',
      '..........hlmmmd.hlmd.',
      '..........hlmkmmmlmmd.',
      '.........hllmkkmmmmDd.',
      '.........hlmmmkmmmmdD.',
      '.........kdddddddDDDk.',
      '.......hhhhllmmmmmdDD.',
      '.......kDDDDDDDDDDDkk.',
      '........hlmmmmmmmmdD..',
      '........hlmkkkkmmmdD..',
      '........hlkjJJjkmmdD..',
      '.......hllkJjjJkmddD..',
      '.......hlmkjJJjkmmdD..',
      '.......hlmmkkkkmmmdD..',
      '.......hlmmmmmmdmmdD..',
      '......hllmmdmmmmdmDD..',
      '......hlmmmmdmmmmdD...',
      '.....hhhllmmmmmmmdDD..',
      '.....kDDDDDDDDDDDDkk..',
      '.....hlmmmmmmmmmdDD...',
      '.hh..hlmmkkkkkmmdDD...',
      'hlld.hlmkijJjikmdDDhl.',
      'lmmdDhlmkiJjjikmdDhlmd',
      'mmdDDhlmkiJjjikmdDlmmD',
      'mmdDhllmkiJjjikmmddmdD',
      'dDDkdddDkiJjjikdDDDDDk',
    ],
    SUNK,
    1,
    2,
  )
  .outline('ink');

// ── 함께 ──────────────────────────────────────────────

const BOARD = { h: 'wood5', l: 'wood4', m: 'wood3', d: 'wood2', k: 'wood1', K: 'wood0', T: 'stone2', t: 'stone1' };
const signpost = new Canvas(16, 24)
  .map(
    [
      '.....lmk......',
      'hhhhhhhhhh....',
      'lllllllllllm..',
      'lKKlKlKKlKlllm',
      'mmmmmmmmmmmm..',
      'dddddddddd....',
      '.....kkk......',
      '....hhhhhhhhhh',
      '..hlllllllllll',
      'hlllKlKKlKlKKl',
      '..mmmmmmmmmmmm',
      '....dddddddddd',
      '.....kkk......',
      '.....lmk......',
      '.....lmk......',
      '.....lmk......',
      '.....lmk......',
      '.....lmk......',
      '..T..lmk......',
      '.Ttt.lmkk.Tt..',
    ],
    BOARD,
    1,
    3,
  )
  .outline('ink2');

/** region([왼, 위, 오른, 아래]) 안에서만 색을 바꾼 그림. */
function redye(canvas, dyes) {
  const out = new Canvas(canvas.width, canvas.height).blit(canvas);
  for (const [[left, top, right, bottom], colors] of dyes) {
    const to = new Map(Object.entries(colors).map((pair) => pair.map(colorIndex)));
    for (let y = top; y <= bottom; y++) {
      for (let x = left; x <= right; x++) if (to.has(canvas.get(x, y))) out.set(x, y, to.get(canvas.get(x, y)));
    }
  }
  return out;
}
const WHOLE = [0, 0, 23, 27];
const APRON = [3, 14, 16, 24];
const coat = ([light, mid, dark]) => ({ jade3: light, jade2: mid, jade1: dark });
const sack = ([light, mid, dark, deep]) => ({ red3: light, red2: mid, red1: dark, red0: deep });
const apron = ([light, dark]) => ({ wood3: light, wood2: dark });
const band = ([light, dark]) => ({ paper3: light, paper1: dark });
const trousers = ([light, dark]) => ({ blue1: light, blue0: dark });
/** 안전지대마다의 옷 색. 이름은 zones.json의 key와 같다. */
const DRESS = {
  east_town: { coat: ['blue4', 'blue3', 'blue2'], apron: ['blue2', 'blue1'], band: ['blue5', 'blue4'], trousers: ['leaf2', 'leaf1'] },
  west_town: { coat: ['red3', 'red2', 'red1'], sack: ['leaf4', 'leaf3', 'leaf2', 'leaf1'], apron: ['red1', 'red0'], band: ['leaf5', 'leaf4'], trousers: ['wood1', 'wood0'] },
  heaven_town: { coat: ['paper3', 'paper2', 'stone3'], sack: ['gold3', 'gold2', 'gold1', 'wood2'], apron: ['paper2', 'paper1'], band: ['gold3', 'gold2'], trousers: ['blue3', 'blue2'] },
  hell_town: { coat: ['plum3', 'plum2', 'plum1'], apron: ['ink3', 'ink2'], band: ['red2', 'red1'], trousers: ['plum1', 'plum0'] },
};
const merchants = Object.fromEntries(
  Object.entries(DRESS).flatMap(([town, dress]) => [
    [`shop_npc_${town}`, props.shop_npc.map((c) => redye(c, [[WHOLE, { ...coat(dress.coat), ...(dress.sack ? sack(dress.sack) : {}) }]]))],
    [
      `smith_npc_${town}`,
      props.smith_npc.map((c) => redye(c, [[APRON, apron(dress.apron)], [[3, 5, 17, 8], band(dress.band)], [[3, 21, 16, 24], trousers(dress.trousers)]])),
    ],
  ]),
);

export const stands = {
  bamboo,
  plum_tree: [plumTree(false), plumTree(true)],
  maple: [
    maple(
      [[[12, 5, 6, 3.6]], [[17, 10, 5.6, 3], [6, 9.5, 5.4, 3.2], [11.5, 9, 4.5, 2.6]], [[5.5, 16, 4.6, 2.6], [18, 16.5, 4.8, 2.5]]],
      [[4, 3], [17, 4], [11, 0], [0, 10], [21, 8], [0, 17], [21, 17], [8, 12], [14, 13]],
      11,
    ),
    maple(
      [[[9, 5.5, 5.5, 3.6], [15, 6.5, 4.5, 3]], [[6, 11, 5, 3], [17, 11.5, 5.6, 3]], [[18, 17, 4, 2.4], [7, 17, 5, 2.5]]],
      [[2, 4], [19, 5], [8, 0], [0, 11], [21, 11], [1, 17], [21, 16], [11, 9], [13, 14]],
      23,
    ),
  ],
  stone_lantern: [stoneLantern],
  pillar: [pillar],
  broken_pillar: [brokenPillar],
  banner: [banner],
  crag_spire: cragSpires,
  white_pillar: [whitePillar],
  cloud_puff: cloudPuffs,
  gold_gate: goldGate,
  bodhi: [
    bodhi(
      [[12, 7, 8, 5.5], [5.5, 11, 5, 4.6], [18.5, 11, 5, 4.6], [12, 12, 8, 5.4]],
      [[0, 13], [4, 15], [8, 17], [14, 16], [18, 14], [21, 12]],
      [[1, 17], [6, 18], [17, 18], [20, 16]],
      7,
    ),
    bodhi(
      [[9, 6.5, 6.5, 5], [16, 8.5, 6, 5], [5, 11.5, 4.6, 4.2], [19, 13, 4.6, 4], [12, 13, 7, 5]],
      [[1, 13], [5, 16], [10, 17], [15, 16], [19, 15], [0, 10]],
      [[0, 17], [4, 19], [16, 20], [20, 19]],
      21,
    ),
  ],
  lotus_lantern: [lotusLantern],
  charred_tree: charredTrees,
  thorn_rock: [thornRock],
  iron_fence: [ironFence],
  sword_tree: swordTrees,
  wisp_lantern: [wispLantern],
  crystal: crystals,
  tentacle: tentacles,
  ruined_spire: [ruinedSpire],
  signpost: [signpost],
  ...merchants,
};
