import { sprite } from '../../lib/canvas.mjs';
import { COAT, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, legsOf, strike, torso, walk } from './figure.mjs';

/** 언월도: 붉은 상모를 단 전립에 검은 전복, 붉은 소매를 입은 무관. */
const C = {
  ...SKIN,
  h: 'ink2', H: 'ink3', i: 'stone1',
  r: 'blue2', R: 'blue3', d: 'blue1',
  A: 'red3', a: 'red2', q: 'red1',
  B: 'stone1', b: 'ink3', D: 'ink2', w: 'paper3', W: 'paper1',
  F: 'red2', f: 'red2', V: 'red1',
  p: 'red1', P: 'red0', k: 'ink3', K: 'ink2',
  t: 'red2', T: 'red3', g: 'gold2', G: 'gold3', o: 'gold1', n: 'ink',
};
const draw = (rows) => sprite(rows, C);

const HAT = [
  '......TtT.......',
  '.....Ttttt......',
  '.....iHhhhh.....',
  '....iHhhhhhh....',
  '....HHhhhhhh....',
  '....GGgggggo....',
  '..iHHHhhhhhhhh..',
  '..nhhhhhhhhhhn..',
];
const head = {
  down: draw([
    ...HAT,
    '...SLsssssSS....',
    '...LLesssseSS...',
    '...LLesssseSS...',
    '...gcsssssscg...',
    '....gssssSSo....',
  ]),
  up: draw([
    ...HAT,
    '...hhhhhhhhhh...',
    '...HHhhhhhhhh...',
    '...HHhhhhhhhh...',
    '....Hhhhhhhh....',
    '.....sssSSS.....',
  ]),
  side: draw([
    '.......TtTt.....',
    '......Ttttttt...',
    '.....iHhhhhtt...',
    '....iHhhhhhhtd..',
    '....HHhhhhhh.t..',
    '....GGgggggo....',
    '..iHHHhhhhhhhh..',
    '..nhhhhhhhhhhn..',
    '..SLsssShhhhh...',
    '..LesssSHhhhh...',
    '..LesssSHhhhh...',
    '..scsssgShhh....',
    '...sssgSS.......',
  ]),
};
const body = drawAll(COAT, C);
// 전복은 등이 허리까지 트여 있어 뒤에서는 붉은 속옷이 보인다.
for (const pose of ['up', 'upSwing']) body[pose].line(7, 1, 7, 3, 'red1').line(8, 1, 8, 3, 'red2');
const figure = { body, legs: legsOf(C) };

const STEEL = {
  l: 'paper3', w: 'blue5', m: 'blue4', n: 'blue3', g: 'gold2', G: 'gold3', r: 'red2', d: 'red1', u: 'wood3', U: 'wood2',
  s: 'skin2', L: 'skin3', S: 'skin1',
};
const steel = (rows) => sprite(rows, STEEL);
const POLE = Array.from({ length: 12 }, () => '.u..');
const glaive = steel([
  'l...', 'll..', 'mwl.', 'mwwl', 'mwwl', 'nwwl', 'nmwl', '.nw.', '.gG.', '.rr.', '.rd.', ...POLE,
]);
const fist = steel(['Ls', 'sS']);

const swept = steel([
  '...........................Uu',
  '........................Uuu..',
  '.....................Uuu.....',
  '..........n.......Uuu........',
  '.......mmmng...Uuu...........',
  '....mmwwwwwrGuu..............',
  '.nmwwwwwwwwgr................',
  'mwwwwwwwwl..rd...............',
  '.llwwwwll...r................',
  '...lllll.....................',
]);
const level = steel([
  '........nn.................',
  '..mmmmmmmwgr...............',
  'mmwwwwwwwwGruuuuuuuuuuuuUU.',
  '.lwwwwwwwwgr...............',
  '..llwwwwll.................',
  '....llll...................',
]);

export const glaiveHero = {
  ...walk((facing, step, bob) => {
    if (facing === 'up') {
      return [
        inked(...torso(figure, 'up', step, 1), [head.up, 1, 1 + bob]),
        armed([glaive.flipX(), 1, 1 + bob]),
        inked([fist, 3, 17 + bob]),
      ];
    }
    return [
      inked(...torso(figure, facing, step, -1), [head[facing], -1, 1 + bob]),
      armed([glaive, 11, 1 + bob]),
      inked([fist, 11, 17 + bob]),
    ];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 1), [head.down, 0, 2]),
      armed([swept, -11, 13]),
      inked([fist, 5, 16], [fist, 11, 14]),
    ),
    up: strike(
      armed([swept.flipY().flipX(), -2, 0]),
      inked(...torso(figure, 'up', 2), [head.up, 0, 2]),
    ),
    side: strike(
      inked([figure.legs.lunge, 1, 21], [figure.body.sideForward, 2, 14], [head.side, 1, 1]),
      armed([level, -14, 15]),
      inked([fist, 2, 16], [fist, 8, 16]),
    ),
  },
};
