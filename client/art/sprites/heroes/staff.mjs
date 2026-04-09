import { sprite } from '../../lib/canvas.mjs';
import { ROBE, SKIN } from '../bodies.mjs';
import { armed, bare, drawAll, inked, strike, torso, walk } from './figure.mjs';

/** 지팡이: 흰 머리를 틀어 올리고 흰 수염을 허리까지 기른 노인. 보랏빛 두루마기에 구부러진 지팡이를 짚는다. */
const C = {
  ...SKIN,
  h: 'paper2', H: 'paper3', n: 'stone3', g: 'gold2',
  P: 'plum3', p: 'plum2', q: 'plum1', Q: 'plum0', w: 'paper3', W: 'paper1',
  t: 'jade2', T: 'jade3', i: 'jade1', k: 'ink3', K: 'ink2',
};
const draw = (rows) => sprite(rows, C);

/** 비녀를 꽂은 상투와 뒤로 넘긴 흰 머리. */
const HAIR = [
  '................',
  '.......Hh.......',
  '.....gHHhng.....',
  '.......Hh.......',
  '....HHHhhhhn....',
  '...HHHhhhhhhn...',
  '..HHHhhhhhhhhn..',
];
const head = {
  down: draw([
    ...HAIR,
    '..HHhLssssShhn..',
    '..HhHHssssHHhn..',
    '..hLLesssseSSn..',
    '..hLLesssseSSn..',
    '..hHHHcsscHHhn..',
    '...HHhhhhhhhn...',
  ]),
  up: draw([
    ...HAIR,
    '..HHHhhhhhhhhn..',
    '..HHhhhhhhhhhn..',
    '..HHhhhHhhhhhn..',
    '..HhhhhhhhHhnn..',
    '...HhnhhhnHhn...',
    '....Hn.sS.Hn....',
  ]),
  side: draw([
    '................',
    '........Hh......',
    '......gHHhng....',
    '........Hh......',
    '....HHHhhhhn....',
    '...HHHhhhhhhn...',
    '..HHHhhhhhhhhn..',
    '..LLsHHhhhhhhn..',
    '..HHssShhhhhhn..',
    '..LesssShhhhnn..',
    '..LesssShhhhn...',
    '.HHcssSShhhn....',
    '.HHhhhSS.hn.....',
  ]),
};
/** 허리까지 내려오는 흰 수염. */
const beard = {
  down: draw(['HHhhhhhn', 'HHhhhhhn', '.Hhhhhn.', '.HhhHhn.', '..Hhhn..', '...Hn...']),
  side: draw(['HHhhn', 'HHhhn', 'HHhn.', 'Hhhn.', 'Hhn..', 'Hn...']),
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
    // 뒤에서는 수염이 보이지 않는다.
    const chin = facing === 'up' ? [] : [[beard[facing], facing === 'side' ? 0 : 4, 14 + bob]];
    const body = inked(...torso(figure, facing, step), ...chin, [head[facing], 0, 1 + bob]);
    if (facing === 'up') return [body, armed([crook.flipX(), 0, 5 + lift]), inked([fist, 1, 17 + bob])];
    return [body, armed([crook, 11, 5 + lift]), inked([fist, 12, 17 + bob])];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 0), [beard.down, 4, 14], [head.down, 0, 1]),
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
      inked(...torso(figure, 'side', 1), [beard.side, 1, 15], [head.side, 1, 2]),
      bare([bigGlow, -13, 11]),
      armed([levelPole, -6, 16]),
      armed([blaze, -11, 13]),
      inked([fist, 2, 16], [fist, 6, 16]),
    ),
  },
};
