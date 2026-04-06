import { sprite } from '../../lib/canvas.mjs';
import { COAT, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, legsOf, strike, torso, walk } from './figure.mjs';

/** 칼과 방패: 뾰족한 투구에 금빛 두정을 박은 푸른 갑옷, 둥근 등나무 방패와 짧은 환도. */
const C = {
  ...SKIN,
  M: 'paper1', m: 'stone3', n: 'stone2', N: 'stone1',
  g: 'gold2', G: 'gold3', o: 'gold1', t: 'red2', T: 'red3',
  v: 'blue2', u: 'blue1',
  A: 'blue3', a: 'blue2', q: 'blue1', B: 'blue3', b: 'blue2', D: 'blue1', w: 'gold2', W: 'gold1',
  r: 'wood2', R: 'gold2', d: 'wood1',
  F: 'blue3', f: 'blue2', V: 'blue1',
  p: 'red1', P: 'red0', k: 'ink3', K: 'ink2',
};
const draw = (rows) => sprite(rows, C);

const HELM = [
  '.......Tt.......',
  '......Tttt......',
  '.......Go.......',
  '......Mmnn......',
  '....MMmmmnnN....',
  '...MMmgmmgnnN...',
  '..MMmmgmmgnnNN..',
  '..gGGGgggggooo..',
];
const head = {
  down: draw([
    ...HELM,
    '..vgLsssssSgvu..',
    '..vvLesssseSuu..',
    '..vgLesssseSgu..',
    '..vvcsssssscuu..',
    '...uussssSSuu...',
  ]),
  up: draw([
    ...HELM,
    '..vvvvvvvvvvuu..',
    '..vgvvgvvgvvgu..',
    '..vvvvvvvvvvuu..',
    '..vgvvgvvgvvgu..',
    '...vvvvvvvvuu...',
  ]),
  side: draw([
    '........Tt......',
    '.......Tttt.....',
    '........Go......',
    '.......Mmnn.....',
    '.....MMmmnnN....',
    '....MMmmgnnnN...',
    '..GMMmmmgnnnNN..',
    '..gGGGgggggooo..',
    '..LLssSvvvvvuu..',
    '..LessSvgvgvgu..',
    '..LessSvvvvvuu..',
    '..scssSvgvgvu...',
    '...sssSSvvuu....',
  ]),
};
/** 갑옷에 박은 두정. 왼쪽 위부터 한 칸 걸러 하나씩. */
const STUDS = {
  down: [[5, 1], [10, 1], [5, 3], [10, 3], [3, 2], [12, 2], [5, 6], [8, 6], [11, 6]],
  up: [[5, 1], [8, 1], [11, 1], [6, 3], [9, 3], [3, 2], [12, 2], [5, 6], [9, 6]],
  side: [[6, 1], [9, 1], [10, 3], [5, 6], [8, 6]],
};
const body = drawAll(COAT, C);
for (const [pose, canvas] of Object.entries(body)) {
  const facing = pose.startsWith('down') ? 'down' : pose.startsWith('up') ? 'up' : 'side';
  for (const [x, y] of STUDS[facing]) canvas.set(x, y, 'gold2');
}
const figure = { body, legs: legsOf(C) };

const S = {
  l: 'paper3', w: 'blue5', m: 'blue3', g: 'gold1', G: 'gold2', u: 'wood1',
  y: 'straw3', Y: 'wood5', z: 'straw2', Z: 'straw1', r: 'red2', R: 'red3', d: 'red1',
  s: 'skin2', L: 'skin3', S: 'skin1',
};
const gear = (rows) => sprite(rows, S);
const round = gear([
  '..YYYy..',
  '.YrrrrZ.',
  'YrRGGrdZ',
  'YrGwGgdZ',
  'yrGGggdZ',
  'yrrggddZ',
  '.zddddZ.',
  '..ZZZZ..',
]);
const roundEdge = gear(['.Yy.', 'YrdZ', 'YrdZ', 'GgdZ', 'GgdZ', 'yrdZ', 'yrdZ', '.ZZ.']);
const upright = gear(['.l.', 'lw.', 'lw.', 'lw.', 'lw.', 'lw.', 'lw.', 'lw.', 'gGg', '.u.', '.G.']);
const fist = gear(['Ls', 'sS']);
const level = gear(['............g..', '.llllllllll.G..', 'lwwwwwwwwwwwGuG', '.mmmmmmmmmm.G..', '............g..']);
const chop = gear(['......g..', '.....gGu.', '....lwGg.', '...lwm.g.', '..lwm....', '.lwm.....', 'lwm......', 'lm.......']);

export const swordShieldHero = {
  ...walk((facing, step, bob) => {
    const dx = facing === 'side' ? -1 : 0;
    const figureLayer = inked(...torso(figure, facing, step, dx), [head[facing], dx, 1 + bob]);
    const swing = step === 0 ? 0 : step === 1 ? 1 : -1;
    if (facing === 'up') {
      return [armed([roundEdge, 0, 14 + bob]), figureLayer, armed([upright, 13, 8 + swing]), inked([fist, 13, 16 + swing])];
    }
    if (facing === 'side') {
      return [armed([upright, 13, 6 + swing]), figureLayer, inked([fist, 12, 14 + swing]), armed([round, 1, 14 + bob])];
    }
    return [figureLayer, armed([upright, 1, 8 + swing]), inked([fist, 1, 16 + swing]), armed([round, 8, 14 + bob])];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 0), [head.down, 0, 1]),
      armed([round, 9, 13]),
      armed([chop, -5, 15]),
      inked([fist, 1, 16]),
    ),
    up: strike(
      armed([roundEdge, -1, 13]),
      armed([chop.flipX().flipY(), 13, 2]),
      inked(...torso(figure, 'up', 2), [head.up, 0, 2]),
    ),
    side: strike(
      armed([round, 9, 13]),
      inked([figure.legs.lunge, 1, 21], [figure.body.sideForward, 2, 14], [head.side, 1, 1]),
      armed([level, -12, 15]),
      inked([fist, 2, 16]),
    ),
  },
};
