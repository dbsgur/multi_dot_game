import { sprite } from '../../lib/canvas.mjs';
import { COAT, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, legsOf, strike, torso, walk } from './figure.mjs';

/** 언월도: 붉은 술을 단 녹색 두건과 금테 두른 녹색 전포, 가슴까지 내려오는 검은 수염의 중원 장수. */
const C = {
  ...SKIN,
  h: 'ink2', H: 'ink3',
  r: 'gold2', R: 'gold3', d: 'gold1',
  A: 'jade3', a: 'jade2', q: 'jade1',
  B: 'jade3', b: 'jade2', D: 'jade1', w: 'gold3', W: 'gold2',
  F: 'jade2', f: 'jade2', V: 'jade1',
  p: 'jade1', P: 'blue0', k: 'ink3', K: 'ink2',
  t: 'red2', T: 'red3', g: 'jade2', G: 'jade3', o: 'jade1', j: 'red2', y: 'gold2', Y: 'gold3', n: 'ink',
};
const draw = (rows) => sprite(rows, C);

/** 꼭대기에 붉은 술을 세운 두건. 금테를 두르고 이마에 붉은 구슬을 박았다. */
const HELM = [
  '.......Tt.......',
  '......TTtt......',
  '.......tt.......',
  '.....GGgggo.....',
  '....GGggggggo...',
  '...GGgggggggoo..',
  '..GGgggjjgggoo..',
  '..YYYyyyyyyyyy..',
];
const head = {
  down: draw([
    ...HELM,
    '..gLLLssssssSo..',
    '..gLLesssseSSo..',
    '..hLLesssseSSh..',
    '...hHhsssshhh...',
    '....hHhhhhhh....',
  ]),
  up: draw([
    ...HELM.slice(0, 6),
    '..GGggggggggoo..',
    '..YYYyyyyyyyyy..',
    '..GGggggggggoo..',
    '..ogogogogogoo..',
    '..Ggogogogogoo..',
    '...ogogogogoo...',
    '....tttttttt....',
  ]),
  side: draw([
    '........Tt......',
    '.......TTtt.....',
    '........tt......',
    '.....GGgggo.....',
    '....GGggggggo...',
    '...GGgggggggoo..',
    '..GGjggggggggo..',
    '..YYYyyyyyyyyy..',
    '..LLsssSggggoo..',
    '..LesssSgogoo...',
    '..LesssShgoo....',
    '..hhhssSho......',
    '..hHhhhSS.......',
  ]),
};
/** 가슴까지 내려오는 수염. */
const beard = {
  down: draw(['hHhhhhhh', '.Hhhhhh.', '.hHhhhh.', '..hhhh..', '...hh...']),
  side: draw(['hHhh', 'hHhh', 'hHh.', 'hh..', 'h...']),
};
const body = drawAll(COAT, C);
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
      inked(...torso(figure, facing, step, -1), [beard[facing], facing === 'side' ? 0 : 3, 14 + bob], [head[facing], -1, 1 + bob]),
      armed([glaive, 11, 1 + bob]),
      inked([fist, 11, 17 + bob]),
    ];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 1), [beard.down, 4, 15], [head.down, 0, 2]),
      armed([swept, -11, 13]),
      inked([fist, 5, 16], [fist, 11, 14]),
    ),
    up: strike(
      armed([swept.flipY().flipX(), -2, 0]),
      inked(...torso(figure, 'up', 2), [head.up, 0, 2]),
    ),
    side: strike(
      inked([figure.legs.lunge, 1, 21], [figure.body.sideForward, 2, 14], [beard.side, 2, 14], [head.side, 1, 1]),
      armed([level, -14, 15]),
      inked([fist, 2, 16], [fist, 8, 16]),
    ),
  },
};
