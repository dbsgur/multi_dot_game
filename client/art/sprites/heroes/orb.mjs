import { sprite } from '../../lib/canvas.mjs';
import { ROBE, SKIN } from '../bodies.mjs';
import { armed, bare, drawAll, inked, strike, torso, walk } from './figure.mjs';

/** 오브: 나뭇가지처럼 솟은 금관에 긴 머리, 색동 소매를 단 하늘빛 예복의 무녀. 손 위에 보랏빛 구슬이 떠다닌다. */
const C = {
  ...SKIN,
  h: 'ink2', H: 'ink3',
  g: 'gold2', G: 'gold3', o: 'gold1', j: 'jade2', J: 'jade3', r: 'red2', R: 'red3',
  P: 'blue5', p: 'blue4', q: 'blue3', Q: 'blue2', w: 'paper3', W: 'paper1',
  t: 'red2', T: 'red3', i: 'red1', k: 'red1', K: 'red0',
};
const draw = (rows) => sprite(rows, C);

const head = {
  down: draw([
    '...G...GG...g...',
    '..GJG.GJJg.gJo..',
    '...G..gGGg..g...',
    '...GG..Gg..go...',
    '...HGHHGghhgh...',
    '..HGGGGggggggo..',
    '..gGrGgjgggrgo..',
    '..hHLsssssSShh..',
    '..gLLesssseSSg..',
    '..JLLesssseSSJ..',
    '..gLLesssseSSg..',
    '..hhcsssssschh..',
    '..hhLssssSSShh..',
  ]),
  up: draw([
    '...G...GG...g...',
    '..GJG.GJJg.gJo..',
    '...G..gGGg..g...',
    '...GG..Gg..go...',
    '...HGHHGghhgh...',
    '..HGGGGggggggo..',
    '..gGrGgjgggrgo..',
    '..hHHhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..hHhhhhhhhhhh..',
    '..hhHhhhhhhhhh..',
  ]),
  side: draw([
    '....G...GG..g...',
    '...GJG.GJJggJo..',
    '....G..gGGg.g...',
    '....GG..Gg.go...',
    '...HHGHHGghghh..',
    '..HGGGGggggggo..',
    '..gGrGgjgggrgo..',
    '..LsssHhhhhhhh..',
    '..LesssghhhhhH..',
    '..LesssJhhhhhh..',
    '..LesssghhhhhH..',
    '..scssShhhhhhh..',
    '...sssShhhhhhh..',
  ]),
};
/** 허리까지 내려오는 머리채. */
const longHair = {
  down: draw(['hh........hh', 'hh........hh', 'Hh........hh', '.h........h.']),
  up: draw(['hHhhhhhhhh', 'hHhhhhhhhh', '.HhhHhhhh.', '.HhhHhhh..', '..hhhhh...', '...RR.....', '...Rr.....']),
  side: draw(['.Hhhhh', '.Hhhhh', '.Hhhhh', '..Hhhh', '..hhh.', '..RR..', '..Rr..']),
};
const STRIPES = ['red2', 'gold2', 'jade2', 'paper3', 'red2'];
/** 소매를 줄마다 다른 색으로 물들인다. */
const SLEEVES = {
  down: { left: [[3, 1], [2, 2], [3, 2], [2, 3], [3, 3], [1, 4], [2, 4], [3, 4]], right: [[12, 1], [12, 2], [13, 2], [12, 3], [13, 3], [12, 4], [13, 4], [14, 4]] },
};
const body = drawAll(ROBE, C);
for (const pose of ['down', 'downSwing', 'up', 'upSwing']) {
  for (const [x, y] of [...SLEEVES.down.left, ...SLEEVES.down.right]) {
    if (body[pose].get(x, y)) body[pose].set(x, y, STRIPES[y - 1]);
  }
}
for (const [pose, cells] of Object.entries({
  side: [[7, 2, 0], [6, 3, 1], [7, 3, 1], [5, 4, 2], [6, 4, 2], [7, 4, 2]],
  sideForward: [[5, 2, 0], [6, 2, 0], [4, 3, 1], [5, 3, 1], [3, 3, 2], [2, 3, 2]],
  sideBack: [[8, 2, 0], [9, 2, 0], [8, 3, 1], [9, 3, 1], [10, 3, 1], [9, 4, 2], [10, 4, 2]],
})) {
  for (const [x, y, stripe] of cells) body[pose].set(x, y, STRIPES[stripe]);
}
const figure = { body };

const O = {
  x: 'paper3', w: 'rose', b: 'plum3', B: 'plum2', d: 'plum1', D: 'plum0', a: 'mist',
  s: 'skin2', L: 'skin3', S: 'skin1',
};
const glass = (rows) => sprite(rows, O);
const orb = glass(['.wbb.', 'wxbBB', 'bxBBd', 'bBBdd', '.Bdd.']);
const halo = glass(['...aaa...', '.aaaaaaa.', '.aaaaaaa.', 'aaaaaaaaa', 'aaaaaaaaa', 'aaaaaaaaa', '.aaaaaaa.', '.aaaaaaa.', '...aaa...']);
const bigOrb = glass(['..wwbb..', '.wxxbBB.', 'wxxbbBBd', 'wxbbBBBd', 'bbbBBBdd', 'bBBBBddD', '.BBBddD.', '..dddD..']);
const bigHalo = glass([
  '....aaaaaa....', '..aaaaaaaaaa..', '.aaaaaaaaaaaa.', '.aaaaaaaaaaaa.', 'aaaaaaaaaaaaaa', 'aaaaaaaaaaaaaa',
  'aaaaaaaaaaaaaa', 'aaaaaaaaaaaaaa', 'aaaaaaaaaaaaaa', 'aaaaaaaaaaaaaa', '.aaaaaaaaaaaa.', '.aaaaaaaaaaaa.',
  '..aaaaaaaaaa..', '....aaaaaa....',
]);
const fist = glass(['Ls', 'sS']);
const floating = (x, y) => [bare([halo, x - 2, y - 2]), armed([orb, x, y])];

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
      bare([bigHalo, 1, 10]),
      armed([bigOrb, 4, 13]),
      inked([fist, 2, 18], [fist, 12, 18]),
    ),
    up: strike(
      bare([bigHalo, 9, 0]),
      armed([bigOrb, 12, 2]),
      inked(...torso(figure, 'up', 2), [longHair.up, 3, 15], [head.up, 0, 2]),
    ),
    side: strike(
      inked(...torso(figure, 'side', 1), [longHair.side, 9, 15], [head.side, 1, 2]),
      bare([bigHalo, -12, 8]),
      armed([bigOrb, -9, 11]),
      inked([fist, 1, 16]),
    ),
  },
};
