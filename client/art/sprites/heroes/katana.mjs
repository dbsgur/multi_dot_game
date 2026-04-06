import { sprite } from '../../lib/canvas.mjs';
import { COAT, FACE, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, strike, torso, walk } from './figure.mjs';

/** 카타나: 흰 머리띠로 머리를 높이 묶고, 짙은 쪽빛 저고리에 통 넓은 흰 바지를 입은 칼잡이. */
const C = {
  ...SKIN,
  h: 'ink2', H: 'ink3', i: 'stone1',
  x: 'paper3', X: 'paper1',
  A: 'blue2', a: 'blue1', q: 'blue0', B: 'blue2', b: 'blue1', D: 'blue0', w: 'paper3', W: 'paper1',
  r: 'red2', R: 'red3', d: 'red1',
  F: 'paper2', f: 'paper1', V: 'stone3', k: 'ink3', K: 'ink2',
};
const draw = (rows) => sprite(rows, C);

const head = {
  down: draw([
    '................',
    '......iHhh......',
    '....iiHHhhhh....',
    '...iHHhhhhhhh...',
    '..iHHhhhhhhhhh..',
    '..HHhhhHhhhhhh..',
    '..HhHhhhhhhhhh..',
    '..xxxxxxxxxxXX..',
    ...FACE.down,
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
    ...FACE.up,
  ]),
  side: draw([
    '................',
    '......iHhh......',
    '.....iHHhhhh....',
    '...iiHHhhhhhh...',
    '..iHHhhhhhhhhh..',
    '..HHhHhhhhhhhh..',
    '..HhhhhHhhhhhh..',
    '..xxxxxxxxxxXX..',
    ...FACE.side,
  ]),
};
/** 높이 묶어 흔들리는 머리채. */
const tail = {
  down: [
    draw(['.iHh.', 'iHHhh', 'xHhhh', 'X.Hhh', '..Hhh', '..Hhh', '..Hhh', '..hh.', '..hh.', '..h..']),
    draw(['.iHhh', 'iHHhh', 'xHhhh', 'X..Hh', '..Hhh', '..Hh.', '.Hhh.', '.hh..', '.h...', '.....']),
  ],
  up: [
    draw(['..xX..', '.iHhh.', '.HHhh.', 'iHhhhh', 'HHhhhh', 'HhhHhh', 'HhHhhh', '.HhHh.', '.hHhh.', '..Hhh.', '..hh..', '..h...']),
    draw(['..xX..', '.iHhh.', '.HHhh.', 'iHhhhh', 'HHhhhh', 'HhhHhh', '.hHhhh', '.HhHhh', '..Hhhh', '...Hhh', '...hh.', '....h.']),
  ],
  side: [
    draw(['..iHh..', 'xiHhhh.', 'X.HHhhh', '...HHhh', '....Hhh', '....hhh', '....Hhh', '....hh.', '...hh..', '...h...']),
    draw(['..iHhh.', 'xiHhhhh', 'X..HHhh', '....Hhh', '.....hh', '......h', '.......', '.......', '.......', '.......']),
  ],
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
      return [armed([sheathed.flipX(), 0, 15 + bob]), body, inked([tail.up[sway], step === 2 ? 4 : 5, 2 + bob])];
    }
    if (facing === 'side') {
      return [inked([tail.side[sway], 8, 1 + bob]), body, armed([hip, 2, 16 + bob])];
    }
    return [inked([tail.down[sway], 10, 1 + bob]), body, armed([sheathed, 2, 15 + bob])];
  }),
  attack: {
    down: strike(
      inked([tail.down[1], 11, 1]),
      inked(...torso(figure, 'down', 0), [head.down, 0, 1]),
      armed([slashDown, -9, 14]),
      inked([fist, 5, 14]),
    ),
    up: strike(
      inked(...torso(figure, 'up', 1), [head.up, 0, 2]),
      inked([tail.up[1], 5, 3]),
      armed([slashUp, 10, 1]),
      inked([fist, 12, 13]),
    ),
    side: strike(
      inked([tail.side[1], 9, 2]),
      inked([legs.sideWide, 1, 21], [figure.body.sideForward, 1, 14], [head.side, 0, 2]),
      armed([slashSide, -14, 13]),
      inked([fist, 1, 16]),
    ),
  },
};
