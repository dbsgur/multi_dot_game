import { sprite } from '../../lib/canvas.mjs';
import { COAT, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, legsOf, strike, torso, walk } from './figure.mjs';

/** 활: 긴 금발 사이로 뾰족한 귀가 솟은 엘프. 이마에 옥빛 머리테를 두르고 풀빛 조끼를 입었다. */
const C = {
  ...SKIN,
  h: 'gold2', H: 'gold3', o: 'gold1', j: 'jade2', J: 'jade3',
  A: 'paper2', a: 'paper1', q: 'stone3', B: 'leaf4', b: 'leaf3', D: 'leaf2', w: 'gold3', W: 'gold2',
  r: 'wood2', R: 'wood3', d: 'wood1',
  F: 'leaf4', f: 'leaf3', V: 'leaf2',
  p: 'wood3', P: 'wood2', k: 'wood1', K: 'wood0',
};
const draw = (rows) => sprite(rows, C);

const HAIR = [
  '................',
  '................',
  '.....HHhhho.....',
  '....HHHhhhhho...',
  '...HHHhhhhhhho..',
  '..HHHhhhhhhhho..',
  '..HHhhhhhhhhho..',
];
const head = {
  down: draw([
    ...HAIR,
    '..HjjjjJJjjjjo..',
    'L.hLLLssssssSh.S',
    'LLhLLesssseSShSS',
    '.shLLesssseSShS.',
    '..hhcsssssscho..',
    '..hhLssssSSSho..',
  ]),
  up: draw([
    ...HAIR,
    '..HjjjjjjjjjJo..',
    'L.HHhhhhhhhhho.S',
    'LLHHhhhHhhhhhoSS',
    '.sHHhhhhhhhhhoS.',
    '..HhhhHhhhhhho..',
    '..HhhhhhhhHhho..',
  ]),
  side: draw([
    ...HAIR,
    '..jjJjjhhhhhho..',
    '..LLsssHhhLhho..',
    '..LesssHhLshho..',
    '..LesssSLshhho..',
    '..scsssSShhho...',
    '...sssSSShho....',
  ]),
};
/** 어깨 아래로 흘러내리는 머리채. */
const longHair = {
  down: draw(['Hh........ho', 'Hh........ho', 'hh........ho', '.h........o.']),
  up: draw(['HHhhhhhhho', 'HhhHhhhhho', 'HhhhhhHhho', '.HhhHhhho.', '..hhhhho..', '...hhho...']),
  side: draw(['.Hhhho', '.Hhhho', '.Hhhho', '..Hhho', '..hho.', '...o..']),
};
const figure = { body: drawAll(COAT, C), legs: legsOf(C) };

const G = {
  l: 'wood5', b: 'wood3', B: 'wood2', g: 'gold2', r: 'red2', R: 'red3', d: 'red1', n: 'paper1', x: 'paper3', X: 'paper1',
  w: 'blue5', m: 'blue3', u: 'wood4', q: 'wood1', Q: 'wood2', k: 'ink3', s: 'skin2', L: 'skin3', S: 'skin1',
};
const gear = (rows) => sprite(rows, G);
const bow = gear([
  'gl..', '.lb.', '..lb', '..lb', '..lb', '..lb', '.rrd', '.rrd', '..lb', '..lb', '..lb', '..lb', '.lb.', 'gb..',
]);
/** 옆모습에서는 눈을 가리지 않게 조금 짧게 든다. */
const shortBow = gear(['gl..', '.lb.', '..lb', '..lb', '.rrd', '.rrd', '..lb', '..lb', '.lb.', 'gb..']);
const quiver = gear(['r.x.r', 'x.r.x', 'QqQqQ', '.Qqq.', '.Qqq.', '.Qqq.', '.ggg.']);
const quiverBack = gear(['r.x...', 'x.r.r.', '.QQ.x.', '.QqQq.', '..Qqqq', '..QqqQ', '...Qqq', '...ggg']);
const fist = gear(['Ls', 'sS']);

const drawnSide = gear([
  '..lg.......',
  '.lb.n......',
  '.lb..n.....',
  'lb....n....',
  'lb.....n...',
  'lb......n..',
  'rr.......n.',
  'rd.......n.',
  'lb......n..',
  'lb.....n...',
  'lb....n....',
  '.lb..n.....',
  '.lb.n......',
  '..bg.......',
]);
const arrowSide = gear(['.w............r', 'wmuuuuuuuuuuuxr', '.m............r']);
const drawnDown = gear([
  '.......n.......',
  '......n.n......',
  '....nn...nn....',
  'g.nn.......nn.g',
  'lbb.........bbl',
  '..lbbb.r.bbbb..',
  '.....bbrrb.....',
]);
/** 머리 위로 당긴 활. 모자에 가리지 않게 더 넓다. */
const drawnUp = gear([
  '........rrrr........',
  '.....lbbbrrbbbl.....',
  '..lbbb........bbbl..',
  '.lb..............bl.',
  'gb................bg',
  '.nn..............nn.',
  '...nnn........nnn...',
]);
const arrowDown = gear(['r.r', 'rxr', '.u.', '.u.', '.u.', '.u.', '.u.', 'www', '.m.']);

export const bowHero = {
  ...walk((facing, step, bob) => {
    const swing = step === 1 ? 1 : 0;
    const dx = facing === 'down' ? 0 : 1;
    const base = torso(figure, facing, step, dx);
    if (facing === 'up') {
      return [
        inked(...base, [longHair.up, dx + 3, 14 + bob], [head.up, dx, 1 + bob]),
        inked([quiverBack, 6, 12 + bob]),
        armed([bow.flipX(), 0, 8 + swing]),
      ];
    }
    if (facing === 'side') {
      return [
        inked([quiver, 11, 13 + bob]),
        inked(...base, [longHair.side, dx + 8, 14 + bob], [head.side, dx, 1 + bob]),
        armed([shortBow.flipX(), 0, 13 + bob - swing]),
      ];
    }
    return [
      inked([quiver, 0, 11 + bob]),
      inked(...base, [longHair.down, dx + 2, 14 + bob], [head.down, dx, 1 + bob]),
      armed([bow, 12, 8 + swing]),
    ];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 0), [longHair.down, 2, 14], [head.down, 0, 1]),
      armed([drawnDown, 0, 15]),
      armed([arrowDown, 6, 14]),
      inked([fist, 7, 14]),
    ),
    up: strike(
      armed([drawnUp, -2, 1]),
      armed([arrowDown.flipY(), 6, 0]),
      inked(...torso(figure, 'up', 2), [longHair.up, 3, 15], [head.up, 0, 2]),
      inked([quiverBack, 5, 13]),
    ),
    side: strike(
      inked([quiver, 11, 13]),
      inked([figure.legs.sideWide, 1, 21], [figure.body.sideForward, 1, 14], [longHair.side, 9, 14], [head.side, 1, 1]),
      armed([drawnSide, -7, 9]),
      armed([arrowSide, -11, 14]),
      inked([fist, -7, 15], [fist, 3, 15]),
    ),
  },
};
