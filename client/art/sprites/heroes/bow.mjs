import { sprite } from '../../lib/canvas.mjs';
import { COAT, FACE, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, legsOf, strike, torso, walk } from './figure.mjs';

/** 활: 꿩 깃을 꽂은 털모자에 물방울무늬 옥빛 저고리를 입은 사냥꾼. 벽화 속 활잡이 차림이다. */
const C = {
  ...SKIN,
  h: 'ink2', H: 'ink3',
  Y: 'wood4', y: 'wood3', z: 'wood2', Z: 'wood1', f: 'jade2', F: 'jade3', V: 'jade1', x: 'paper3', X: 'paper1',
  A: 'jade3', a: 'jade2', q: 'jade1', B: 'jade3', b: 'jade2', D: 'jade1', w: 'wood1', W: 'wood0',
  r: 'wood1', R: 'wood3', d: 'wood0',
  p: 'paper1', P: 'stone3', k: 'wood1', K: 'wood0', t: 'red2',
};
const draw = (rows) => sprite(rows, C);

const CAP = [
  '................',
  '................',
  '.....YYyyzz.....',
  '....YyyyyyzZ....',
  '...YyyyyyyzzZ...',
  '..xXxxXxxXxxXX..',
  '..XxxXxxXxxXxX..',
];
const head = {
  down: draw([...CAP, '..hSsssssssSSh..', ...FACE.down]),
  up: draw([...CAP, '..hhhhhhhhhhhh..', ...FACE.up]),
  side: draw([...CAP, '..SssSShhhhhhh..', ...FACE.side]),
};
const body = drawAll(COAT, C);
const DOTS = {
  down: [[5, 1], [10, 2], [6, 3], [3, 3], [12, 3], [5, 6], [10, 6]],
  up: [[5, 1], [9, 1], [7, 2], [5, 3], [10, 3], [5, 6], [10, 6]],
  side: [[7, 1], [10, 2], [6, 6], [9, 6], [5, 3]],
};
for (const [pose, canvas] of Object.entries(body)) {
  const facing = pose.startsWith('down') ? 'down' : pose.startsWith('up') ? 'up' : 'side';
  for (const [x, y] of DOTS[facing]) canvas.set(x, y, 'paper3');
}
const figure = { body, legs: legsOf(C) };

const G = {
  l: 'wood5', b: 'wood3', B: 'wood2', g: 'gold2', r: 'red2', R: 'red3', d: 'red1', n: 'paper1', x: 'paper3', X: 'paper1',
  w: 'blue5', m: 'blue3', u: 'wood4', q: 'wood1', Q: 'wood2', k: 'ink3', s: 'skin2', L: 'skin3', S: 'skin1',
};
const gear = (rows) => sprite(rows, G);
/** 높이 솟은 꿩 깃. */
const feather = gear(['xxx....', 'xRRxx..', '.xxRRx.', '...xrRx', '....xrR', '.....xr']);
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
    const dx = facing === 'down' ? -1 : 1;
    const base = torso(figure, facing, step, dx);
    if (facing === 'up') {
      return [
        inked([feather.flipX(), 8, bob]),
        inked(...base, [head.up, dx, 1 + bob]),
        inked([quiverBack, 6, 12 + bob]),
        armed([bow.flipX(), 0, 8 + swing]),
      ];
    }
    if (facing === 'side') {
      return [
        inked([feather.flipX(), 8, bob]),
        inked([quiver, 11, 13 + bob]),
        inked(...base, [head.side, dx, 1 + bob]),
        armed([shortBow.flipX(), 0, 13 + bob - swing]),
      ];
    }
    return [
      inked([feather, 1, bob]),
      inked([quiver, 0, 11 + bob]),
      inked(...base, [head.down, dx, 1 + bob]),
      armed([bow, 12, 8 + swing]),
    ];
  }),
  attack: {
    down: strike(
      inked([feather, 2, 0]),
      inked(...torso(figure, 'down', 0), [head.down, 0, 1]),
      armed([drawnDown, 0, 15]),
      armed([arrowDown, 6, 14]),
      inked([fist, 7, 14]),
    ),
    up: strike(
      armed([drawnUp, -2, 1]),
      armed([arrowDown.flipY(), 6, 0]),
      inked([feather.flipX(), 8, 1]),
      inked(...torso(figure, 'up', 2), [head.up, 0, 2]),
      inked([quiverBack, 5, 13]),
    ),
    side: strike(
      inked([feather.flipX(), 8, 0]),
      inked([quiver, 11, 13]),
      inked([figure.legs.sideWide, 1, 21], [figure.body.sideForward, 1, 14], [head.side, 1, 1]),
      armed([drawnSide, -7, 9]),
      armed([arrowSide, -11, 14]),
      inked([fist, -7, 15], [fist, 3, 15]),
    ),
  },
};
