import { sprite } from '../../lib/canvas.mjs';
import { COAT, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, strike, torso, walk } from './figure.mjs';

/** 카타나: 눈만 내놓은 짙은 쪽빛 두건과 복면, 붉은 머리띠의 긴 끈을 뒤로 날리는 닌자. */
const C = {
  ...SKIN,
  h: 'blue0', H: 'blue1', i: 'blue2',
  x: 'red2', X: 'red1', m: 'stone3',
  A: 'blue1', a: 'blue0', q: 'ink2', B: 'blue1', b: 'blue0', D: 'ink2', w: 'stone1', W: 'ink3',
  r: 'red2', R: 'red3', d: 'red1',
  F: 'blue1', f: 'blue0', V: 'ink2', k: 'ink3', K: 'ink2',
};
const draw = (rows) => sprite(rows, C);
/** 머리띠에서 뒤로 날리는 붉은 끈. 모양은 같고 색만 다르게 읽는다. */
const band = (rows) => sprite(rows, { h: 'red2', H: 'red3', i: 'red3', x: 'red1', X: 'red0' });

const head = {
  down: draw([
    '................',
    '......iHhh......',
    '....iiHHhhhh....',
    '...iHHhhhhhhh...',
    '..iHHhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..HhHhhhhhhhhh..',
    '..xxxxxmmxxxXX..',
    '..hLLLssssssSh..',
    '..hLLesssseSSh..',
    '..HhLesssseShh..',
    '...HHhhhhhhhh...',
    '....Hhhhhhhh....',
  ]),
  up: draw([
    '................',
    '......iHhh......',
    '....iiHHhhhh....',
    '...iHHhhhhhhh...',
    '..iHHhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..xxxxxxxxxxXX..',
    '..HHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '...Hhhhhhhhhh...',
    '....hhhhhhhh....',
  ]),
  side: draw([
    '................',
    '......iHhh......',
    '.....iHHhhhh....',
    '...iiHHhhhhhh...',
    '..iHHhhhhhhhhh..',
    '..HHhHhhhhhhhh..',
    '..HhhhhHhhhhhh..',
    '..mxxxxxxxxxXX..',
    '..LLsssHhhhhhh..',
    '..LesssHhhhhhh..',
    '..LesssHhhhhhh..',
    '..HHhhhhhhhhh...',
    '...Hhhhhhh......',
  ]),
};
/** 뒤로 길게 날리는 머리띠의 끈. 매듭은 머리띠 높이에 있다. */
const tail = {
  down: [band(['Hh.', 'xHh', '.xH', '..h']), band(['Hh.', 'xH.', 'xHh', '.x.'])],
  up: [band(['.HH.', '.Hh.', 'Hh.H', 'h..h', 'x..h', '...x']), band(['.HH.', '.Hh.', '.HhH', 'Hh.h', 'h..x', 'x...'])],
  side: [band(['Hh...', 'xHhh.', '..xHh', '....x']), band(['Hhh..', 'x.Hhh', '...xH', '.....'])],
};
const legs = {
  stand: draw(['...FffVVFffV....', '...FffV.FffV....']),
  stepLeft: draw(['...FffVVFffV....', '...FffV..kK.....']),
  stepRight: draw(['...FffVVFffV....', '....kK..FffV....']),
  side: draw(['...FffffVV......', '...FfffVV.......']),
  sideWide: draw(['..FffVFfffVV....', '..FfV...FfVV....']),
  sideWideOther: draw(['..FffVFfffVV....', '..kkK....kkK....']),
};
const figure = { body: drawAll(COAT, C), legs };

const S = {
  l: 'paper3', w: 'blue5', m: 'blue3', g: 'gold2', G: 'gold3', r: 'red2', d: 'red1', D: 'red0', x: 'paper2', k: 'ink3',
  s: 'skin2', L: 'skin3', S: 'skin1',
};
const steel = (rows) => sprite(rows, S);
/** 허리에 비스듬히 찬 붉은 칼집과 자루. */
const sheathed = steel([
  'xk...........',
  'kxk..........',
  '..xg.........',
  '...Grr.......',
  '....ddrr.....',
  '......ddrr...',
  '........ddrr.',
  '..........ddg',
]);
const hip = steel(['xkxG.........', '.kxgrrrr.....', '....dddrrrr..', '.......dddrrg', '..........dd.']);
const fist = steel(['Ls', 'sS']);

const slashSide = steel([
  'l................',
  'mll..............',
  '.mwwll...........',
  '..mmwwwllllllg...',
  '....mmmwwwwwwGkxk',
  '........mmmmmg...',
]);
const slashDown = steel([
  '...............kx',
  '.............gkx.',
  '...........lwGk..',
  '.........lwwm.g..',
  '.......lwwm......',
  '.....lwwm........',
  '...lwwm..........',
  '.lwwm............',
  'lwm..............',
]);
const slashUp = steel([
  '.........l', '........lw', '........lm', '.......lwm', '.......lm.', '......lwm.', '......lm..', '.....lwm..',
  '.....lm...', '....lwm...', '....lm....', '..gGgm....', '...kGg....', '..xk......', '..k.......',
]);

export const katanaHero = {
  ...walk((facing, step, bob) => {
    const sway = step === 1 ? 1 : 0;
    const dx = facing === 'up' ? 0 : -1;
    const body = inked(...torso(figure, facing, step, dx), [head[facing], dx, 1 + bob]);
    if (facing === 'up') {
      return [armed([sheathed.flipX(), 0, 15 + bob]), body, inked([tail.up[sway], 6, 8 + bob])];
    }
    if (facing === 'side') {
      return [inked([tail.side[sway], 11, 7 + bob]), body, armed([hip, 2, 16 + bob])];
    }
    return [inked([tail.down[sway], 12, 7 + bob]), body, armed([sheathed, 2, 15 + bob])];
  }),
  attack: {
    down: strike(
      inked([tail.down[1], 13, 7]),
      inked(...torso(figure, 'down', 0), [head.down, 0, 1]),
      armed([slashDown, -9, 14]),
      inked([fist, 5, 14]),
    ),
    up: strike(
      inked(...torso(figure, 'up', 1), [head.up, 0, 2]),
      inked([tail.up[1], 6, 9]),
      armed([slashUp, 10, 1]),
      inked([fist, 12, 13]),
    ),
    side: strike(
      inked([tail.side[1], 12, 8]),
      inked([legs.sideWide, 1, 21], [figure.body.sideForward, 1, 14], [head.side, 0, 2]),
      armed([slashSide, -14, 13]),
      inked([fist, 1, 16]),
    ),
  },
};
