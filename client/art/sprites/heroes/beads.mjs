import { sprite } from '../../lib/canvas.mjs';
import { ROBE, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, strike, torso, walk } from './figure.mjs';

/** 염주: 풀빛 살갗에 뾰족한 귀, 아래턱에서 엄니가 솟은 오크 스님. 민머리에 잿빛 승복, 주황 가사를 두르고 염주를 목에 걸었다. */
const C = {
  ...SKIN,
  L: 'leaf5', s: 'leaf4', S: 'leaf3', c: 'leaf3',
  x: 'paper2', v: 'paper3', g: 'stone3',
  P: 'paper1', p: 'stone3', q: 'stone2', Q: 'stone1', w: 'paper2', W: 'paper1',
  t: 'wood2', T: 'wood3', i: 'wood1', k: 'wood3', K: 'wood2',
  O: 'red3', o: 'red2', r: 'red2', R: 'red1', G: 'gold2',
};
const draw = (rows) => sprite(rows, C);

const DOME = [
  '................',
  '................',
  '................',
  '.....LLLsss.....',
  '....LxxLssss....',
  '...LxxLLsssss...',
  '...LLLLLssssS...',
];
const head = {
  down: draw([
    ...DOME,
    '...LLLssssssS...',
    '..LSSSSssSSSSS..',
    '.LsLLesssseSSsS.',
    '..SLvessssevSS..',
    '...LvsSSSSsvS...',
    '....LssssssS....',
  ]),
  up: draw([
    ...DOME,
    '...LLLssssssS...',
    '..LLLLssssssSS..',
    '.LsLLssssssSSsS.',
    '..SLLssssssSSS..',
    '...LsssssssSS...',
    '....ssSssSSS....',
  ]),
  side: draw([
    '................',
    '................',
    '................',
    '.....LLLsss.....',
    '....LxxLssss....',
    '...LxxLLsssssS..',
    '..LLLLLssssssS..',
    '..LLLsssssssSS..',
    '..SSSssssLssSS..',
    '..LesssLLssSSS..',
    '..LesssLsSssSS..',
    '..vSSssSsssSS...',
    '...vssSSSSS.....',
  ]),
};
const figure = { body: drawAll(ROBE, C) };
/** 한쪽 어깨에서 반대쪽 허리로 흘러내린 가사. */
const kasaya = {
  down: draw([
    '........oor.',
    '........Ooor',
    '.........Oor',
    '.........Oor',
    '........Oorr',
    '.......OoorR',
    '..OOOOoorrR.',
    '.OOooooorrR.',
  ]),
  up: draw([
    '.OOo........',
    'OOoor.......',
    'OOooor......',
    '..Ooorr.....',
    '..OOooorr...',
    '...OOooorrR.',
    '....OOooorR.',
    '.....Ooorrr.',
  ]),
  side: draw(['..OoorR..', '.OOoorrR.', '.....orrR', '.....orrR', '.....orrR', '....oorrR', '..Ooorrr.', '.OOooorrR']),
};

const B = { h: 'jade3', b: 'jade2', d: 'jade1', s: 'leaf4', L: 'leaf5', S: 'leaf3' };
const wood = (rows) => sprite(rows, B);
const bead = wood(['hb', 'bd']);
/** 목에 건 굵은 염주. 한 알씩 외곽선을 둘러 1배에서도 알이 세어지고, 승복에 없는 옥빛이라 묻히지 않는다. */
const NECKLACE = {
  down: [[2, 14], [12, 14], [4, 16], [10, 16], [7, 17]],
  up: [[2, 14], [12, 14], [5, 14], [9, 14]],
  side: [[8, 14], [5, 15], [3, 17]],
};
const string = (cells, dx, dy) => cells.map(([x, y]) => armed([bead, x + dx, y + dy]));
const bigFist = wood(['.LLss.', 'LsLsLs', 'LsSsSS', 'sssSSS', '.SSSS.']);
/** 염주를 감은 손. */
const wrap = wood(['hbhb', 'bdbd']);
const sideFist = wood(['.LLs...', 'LsssbhS', 'sSssdbS', 'SsSSbhS', '.SS....']);

const dressed = (facing, step, bob, dx = 0) => [
  inked(...torso(figure, facing, step, dx), [kasaya[facing], dx + (facing === 'side' ? 4 : 2), 14]),
  ...string(NECKLACE[facing], dx, bob),
  inked([head[facing], dx, 1 + bob]),
];

export const beadsHero = {
  ...walk((facing, step, bob) => dressed(facing, step, bob)),
  attack: {
    down: strike(...dressed('down', 0, 0), armed([bigFist, 0, 18])),
    up: strike(armed([bigFist, 12, 5], [wrap, 13, 10]), ...dressed('up', 2, 1)),
    side: strike(...dressed('side', 1, 1, 1), armed([sideFist, -6, 15])),
  },
};
