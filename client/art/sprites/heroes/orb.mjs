import { sprite } from '../../lib/canvas.mjs';
import { ROBE, SKIN } from '../bodies.mjs';
import { armed, bare, drawAll, inked, strike, torso, walk } from './figure.mjs';

/** 오브: 끝이 꺾인 검은 꼬깔모자에 붉은 긴 머리, 보랏빛 깃을 단 검은 옷의 마녀. 곁에 보랏빛 구슬이 떠다닌다. */
const C = {
  ...SKIN,
  h: 'red1', H: 'red2',
  k: 'ink2', K: 'ink3', n: 'ink',
  b: 'plum2', B: 'plum3', g: 'gold2', G: 'gold3',
  P: 'stone1', p: 'ink3', q: 'ink2', Q: 'ink2', w: 'plum3', W: 'plum2',
  t: 'gold2', T: 'gold3', i: 'gold1',
  r: 'plum2', R: 'plum3',
};
const draw = (rows) => sprite(rows, C);
/** 신발만 옷과 다른 색으로 그린다. 모자와 같은 글자를 쓰기 때문이다. */
const BOOTS = { ...C, k: 'plum1', K: 'plum0' };

/** 챙이 넓고 끝이 뒤로 꺾인 꼬깔모자. 띠에 금빛 죔쇠가 있다. */
const HAT = {
  down: [
    '..........Kk....',
    '.........Kkk....',
    '........Kkkn....',
    '.......KKkkn....',
    '......KKkkkkn...',
    '.....BbbgGbbbb..',
    '..KKKkkkkkkkknn.',
    '.KKkkkkkkkkkkknn',
  ],
  up: [
    '....kK..........',
    '....kkK.........',
    '....nkkK........',
    '....nkkKK.......',
    '...nkkkkKK......',
    '..bbbbbbbbB.....',
    '.nnkkkkkkkkkKKK.',
    'nnkkkkkkkkkkkKK.',
  ],
  side: [
    '...........Kk...',
    '..........Kkk...',
    '.........Kkkn...',
    '........KKkkn...',
    '.......KKkkkkn..',
    '......BbbbbbbbB.',
    '..KKKkkkkkkkkkn.',
    'KKKkkkkkkkkkkknn',
  ],
};
const head = {
  down: draw([
    ...HAT.down,
    '..hHLsssssSShh..',
    '..hLLesssseSSh..',
    '..hLLesssseSSh..',
    '..hhcsssssschh..',
    '..hhLssssSSShh..',
  ]),
  up: draw([
    ...HAT.up,
    '..hHHhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..hHhhhhhhhhhh..',
    '..hhHhhhhhhhhh..',
  ]),
  side: draw([
    ...HAT.side,
    '..LLsssHhhhhhh..',
    '..LesssHhhhhhh..',
    '..LesssShhhhhh..',
    '..scssShhhhhhh..',
    '...sssShhhhhhh..',
  ]),
};
/** 허리까지 내려오는 머리채. 끝을 보랏빛 끈으로 묶었다. */
const longHair = {
  down: draw(['hh........hh', 'hh........hh', 'Hh........hh', '.h........h.']),
  up: draw(['hHhhhhhhhh', 'hHhhhhhhhh', '.HhhHhhhh.', '.HhhHhhh..', '..hhhhh...', '...RR.....', '...Rr.....']),
  side: draw(['.Hhhhh', '.Hhhhh', '.Hhhhh', '..Hhhh', '..hhh.', '..RR..', '..Rr..']),
};
const figure = { body: drawAll(ROBE, BOOTS) };

const O = {
  x: 'paper3', w: 'rose', b: 'plum3', B: 'plum2', d: 'plum1', D: 'plum0', a: 'mist', v: 'plumVeil', n: 'ink',
  s: 'skin2', L: 'skin3', S: 'skin1',
};
const glass = (rows) => sprite(rows, O);
const orb = glass(['.wbb.', 'wxbBB', 'bxBBd', 'bBBdd', '.Bdd.']);
const halo = glass(['...aaa...', '.aaaaaaa.', '.aaaaaaa.', 'aaaaaaaaa', 'aaaaaaaaa', 'aaaaaaaaa', '.aaaaaaa.', '.aaaaaaa.', '...aaa...']);
/** 쏘는 동안 안쪽부터 밝아진 구슬. 둘레의 빛은 걷던 때와 같은 크기라 환생 테두리가 구슬에 붙어 돈다. */
const lit = glass(['.xxw.', 'xxxwb', 'xxwbB', 'wwbBd', '.bBd.']);
/** 손끝에 맺힌 검은 탄. 날아가는 것은 `fx/bolt_orb`가 잇는다. */
const mote = glass(['.vbbv.', 'vbnnbv', 'bnnnnb', 'bnnnnb', 'vbnnbv', '.vbbv.']);
const fist = glass(['Ls', 'sS']);
const floating = (x, y) => [bare([halo, x - 2, y - 2]), armed([orb, x, y])];
/** 쏠 때도 구슬은 걷던 자리 가까이에 떠 있고 밝아지기만 한다. */
const charged = (x, y) => [bare([halo, x - 2, y - 2]), armed([lit, x, y])];

export const orbHero = {
  ...walk((facing, step, bob) => {
    const lift = [0, 1, -1][step];
    const [hairX, hairY] = { down: [2, 14], up: [3, 14], side: [8, 14] }[facing];
    const layer = inked(...torso(figure, facing, step), [longHair[facing], hairX, hairY + bob], [head[facing], 0, 1 + bob]);
    if (facing === 'up') return [layer, ...floating(0, 14 + lift)];
    if (facing === 'side') return [layer, ...floating(0, 14 + lift)];
    return [layer, ...floating(11, 14 + lift)];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 0), [longHair.down, 2, 14], [head.down, 0, 1]),
      ...charged(12, 13),
      bare([mote, 2, 16]),
    ),
    up: strike(
      bare([mote, 10, 0]),
      inked(...torso(figure, 'up', 2), [longHair.up, 3, 15], [head.up, 0, 2]),
      ...charged(-1, 13),
    ),
    side: strike(
      inked(...torso(figure, 'side', 1), [longHair.side, 9, 15], [head.side, 1, 2]),
      ...charged(-5, 9),
      bare([mote, -6, 16]),
      inked([fist, 0, 17]),
    ),
  },
};
