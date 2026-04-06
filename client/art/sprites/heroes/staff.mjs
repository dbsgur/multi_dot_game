import { sprite } from '../../lib/canvas.mjs';
import { FACE, ROBE, SKIN } from '../bodies.mjs';
import { armed, bare, drawAll, inked, strike, torso, walk } from './figure.mjs';

/** 지팡이: 넓은 삿갓에 보랏빛 두루마기를 입은 술사. 구부러진 나무 끝에 불씨를 달고 다닌다. */
const C = {
  ...SKIN,
  h: 'ink2', H: 'ink3',
  Y: 'wood5', y: 'wood4', z: 'wood3', Z: 'wood2',
  P: 'plum3', p: 'plum2', q: 'plum1', Q: 'plum0', w: 'paper3', W: 'paper1',
  t: 'jade2', T: 'jade3', i: 'jade1', k: 'ink3', K: 'ink2',
};
const draw = (rows) => sprite(rows, C);

const SATGAT = [
  '.......Yy.......',
  '......YYyz......',
  '.....YYyyyz.....',
  '....YYyzyyyz....',
  '...YYyyyzyyzz...',
  '..YYzyyyyyzyzz..',
  '.YYyyzyyyyyzyzz.',
  '.ZZZZZZZZZZZZZZ.',
];
const head = {
  down: draw([...SATGAT, '..hSsssssssSSh..', ...FACE.down.slice(1)]),
  up: draw([...SATGAT, ...FACE.up]),
  side: draw([...SATGAT, '..SssSShhhhhhh..', ...FACE.side.slice(1)]),
};
const figure = { body: drawAll(ROBE, C) };

const W = {
  u: 'wood3', U: 'wood2', v: 'wood1', g: 'gold2', G: 'gold3', x: 'paper3', o: 'gold1', r: 'red2',
  s: 'skin2', L: 'skin3', S: 'skin1', a: 'goldVeil',
};
const wood = (rows) => sprite(rows, W);
const POLE = Array.from({ length: 11 }, () => '..uU.');
const crook = wood(['.uu..', 'uGgu.', 'uxGgU', 'ugguU', '.o.uU', '..uU.', ...POLE]);
const fist = wood(['Ls', 'sS']);
const bigGlow = wood([
  '...aaaa...', '.aaaaaaaa.', '.aaaaaaaa.', 'aaaaaaaaaa', 'aaaaaaaaaa', 'aaaaaaaaaa', 'aaaaaaaaaa', '.aaaaaaaa.',
  '.aaaaaaaa.', '...aaaa...',
]);
const blaze = wood(['..gg..', '.gGGo.', 'gGxxGo', 'gGxxGo', '.gGGo.', '..oo..']);
const levelPole = wood(['uUuUuUuUuUuUu', 'vvvvvvvvvvvvv']);
const raised = wood(['.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.']);

export const staffHero = {
  ...walk((facing, step, bob) => {
    const lift = step === 1 ? 0 : 1;
    const body = inked(...torso(figure, facing, step), [head[facing], 0, 1 + bob]);
    if (facing === 'up') return [body, armed([crook.flipX(), 0, 5 + lift]), inked([fist, 1, 17 + bob])];
    return [body, armed([crook, 11, 5 + lift]), inked([fist, 12, 17 + bob])];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 0), [head.down, 0, 1]),
      bare([bigGlow, 3, 13]),
      armed([blaze, 5, 15]),
      inked([fist, 2, 17], [fist, 12, 17]),
    ),
    up: strike(
      bare([bigGlow, 10, 0]),
      armed([raised, 13, 7]),
      inked(...torso(figure, 'up', 2), [head.up, 0, 2]),
      armed([blaze, 12, 2]),
    ),
    side: strike(
      inked(...torso(figure, 'side', 1), [head.side, 1, 2]),
      bare([bigGlow, -13, 11]),
      armed([levelPole, -6, 16]),
      armed([blaze, -11, 13]),
      inked([fist, 2, 16], [fist, 6, 16]),
    ),
  },
};
