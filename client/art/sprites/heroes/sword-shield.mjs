import { sprite } from '../../lib/canvas.mjs';
import { COAT, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, legsOf, strike, torso, walk } from './figure.mjs';

/** 칼과 방패: 금빛 십자를 세운 흰 투구와 사슬 두건, 금 십자를 놓은 흰 겉옷과 푸른 망토의 성기사. 십자를 새긴 푸른 방패와 곧은 칼. */
const C = {
  ...SKIN,
  M: 'paper3', m: 'paper2', n: 'paper1', N: 'stone3',
  g: 'gold2', G: 'gold3', o: 'gold1',
  v: 'stone3', u: 'stone2', i: 'paper1',
  A: 'stone3', a: 'stone2', q: 'stone1', B: 'paper3', b: 'paper2', D: 'paper1', w: 'gold2', W: 'gold1',
  r: 'blue2', R: 'gold2', d: 'blue1',
  F: 'blue3', f: 'blue2', V: 'blue1',
  p: 'stone3', P: 'stone2', k: 'ink3', K: 'ink2',
};
const draw = (rows) => sprite(rows, C);

const HELM = [
  '.......Gg.......',
  '......GGgo......',
  '.......Go.......',
  '.....MmmnnN.....',
  '....MMmmmnnN....',
  '...MMmmmmnnnN...',
  '..MMmmmmmmnnNN..',
  '..gGGGgggggooo..',
];
const head = {
  down: draw([
    ...HELM,
    '..viLsssssSivu..',
    '..vvLesssseSuu..',
    '..viLesssseSiu..',
    '..vvcsssssscuu..',
    '...uussssSSuu...',
  ]),
  up: draw([
    ...HELM,
    '..vvvvvvvvvvuu..',
    '..vivvivvivviu..',
    '..vvvvvvvvvvuu..',
    '..vivvivvivviu..',
    '...vvvvvvvvuu...',
  ]),
  side: draw([
    '........Gg......',
    '.......GGgo.....',
    '........Go......',
    '......MmmnnN....',
    '.....MMmmnnN....',
    '....MMmmmnnnN...',
    '..GMMmmmmnnnNN..',
    '..gGGGgggggooo..',
    '..LLssSvvvvvuu..',
    '..LessSvivivuu..',
    '..LessSvvvvvuu..',
    '..scssSvivivu...',
    '...sssSSvvuu....',
  ]),
};
/** 가슴의 금 십자. 깃의 세로줄에 가로대를 놓는다. */
const CROSS = [[6, 2, 'gold2'], [9, 2, 'gold1']];
/** 등을 덮는 푸른 망토와 그 위의 금 십자. [x, y]는 몸 그림 안의 자리다. */
const CAPE = ['blue3', 'blue3', 'blue2', 'blue2', 'blue2', 'blue2', 'blue1', 'blue1'];
const CAPE_CROSS = [[7, 1], [8, 1], [6, 2], [7, 2], [8, 2], [9, 2], [7, 3], [8, 3], [7, 4], [8, 4]];
const body = drawAll(COAT, C);
for (const [pose, canvas] of Object.entries(body)) {
  if (pose.startsWith('down')) for (const [x, y, color] of CROSS) canvas.set(x, y, color);
  if (!pose.startsWith('up')) continue;
  for (let y = 0; y < canvas.height; y++) {
    for (let x = 4; x < 12; x++) if (canvas.get(x, y)) canvas.set(x, y, CAPE[x - 4]);
  }
  for (const [x, y] of CAPE_CROSS) canvas.set(x, y, x === 7 ? 'gold2' : 'gold1');
}
const figure = { body, legs: legsOf(C) };

const S = {
  l: 'paper3', w: 'blue5', m: 'blue3', g: 'gold1', G: 'gold2', u: 'wood1',
  H: 'gold3', b: 'blue2', B: 'blue1', p: 'paper1', e: 'stone3', E: 'stone2',
  s: 'skin2', L: 'skin3', S: 'skin1',
};
const gear = (rows) => sprite(rows, S);
const round = gear([
  '..ppee..',
  '.pmHGbE.',
  'pmmHGbbE',
  'pHHHGGGE',
  'eGGGGggE',
  'embGgbBE',
  '.EbGgBE.',
  '..EEEE..',
]);
const roundEdge = gear(['.pe.', 'pmbE', 'pmbE', 'HGgE', 'HGgE', 'pmbE', 'pmbE', '.EE.']);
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
