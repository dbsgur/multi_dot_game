import { sprite } from '../../lib/canvas.mjs';
import { COAT, SKIN } from '../bodies.mjs';
import { armed, drawAll, inked, legsOf, strike, torso, walk } from './figure.mjs';

/** 조선쌍칼: 챙 넓은 검은 갓에 구슬 갓끈, 옥색 도포에 붉은 술띠를 맨 검객. */
const C = {
  ...SKIN,
  h: 'ink2', H: 'ink3', i: 'stone1',
  k: 'ink2', K: 'ink3', n: 'ink', g: 'gold2', G: 'gold3',
  r: 'red2', R: 'red3', d: 'red1',
  A: 'blue5', a: 'blue4', q: 'blue3', B: 'blue5', b: 'blue4', D: 'blue3', w: 'paper3', W: 'paper1',
  F: 'blue4', f: 'blue4', V: 'blue3',
  p: 'paper2', P: 'paper1',
};
const draw = (rows) => sprite(rows, C);
/** 신발만 갓과 다른 색으로 그린다. 같은 글자를 쓰기 때문이다. */
const SHOES = { ...C, k: 'ink3', K: 'ink2' };

/** 대우가 높고 양태가 넓은 갓. */
const GAT = [
  '................',
  '.....KKkkkn.....',
  '.....Kkkkkn.....',
  '.....Kkkkkn.....',
  '.....Kkkkkn.....',
  '....nkkkkkkn....',
  'KKKkkkkkkkkkknnn',
  '.nnkkkkkkkkknnn.',
];
const head = {
  down: draw([
    ...GAT,
    '..hHLLssssSShh..',
    '..gLLesssseSSg..',
    '..hLLesssseSSh..',
    '..gLcsssssscSg..',
    '..G.LssssSSS.g..',
  ]),
  up: draw([
    ...GAT,
    '..hHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '...Hhhhhhhhhh...',
    '....hhhhhhhh....',
  ]),
  side: draw([
    '................',
    '......KKkkkn....',
    '......Kkkkkn....',
    '......Kkkkkn....',
    '......Kkkkkn....',
    '.....nkkkkkkn...',
    'KKKkkkkkkkkkknnn',
    '.nnkkkkkkkkknnn.',
    '..LLsssHhhhhhh..',
    '..LesgsSHhhhhh..',
    '..LessgSHhhhhh..',
    '..scssgSShhhh...',
    '...sssGSS.......',
  ]),
};
const figure = { body: drawAll(COAT, C), legs: legsOf(SHOES) };

const S = {
  l: 'paper3', w: 'blue4', m: 'blue3', g: 'gold1', G: 'gold2', u: 'wood1', r: 'red2', s: 'skin2', L: 'skin3', S: 'skin1',
};
const steel = (rows) => sprite(rows, S);
/** 위로 세워 든 짧은 칼. 화면 왼쪽 손 기준이고 오른쪽은 뒤집어 쓴다. */
const upright = steel(['l..', 'lw.', 'lw.', '.lw', '.lw', '.lw', '.lw', '.lw', 'gGg', '.u.', '.r.']);
const fist = steel(['Ls', 'sS']);
/** 옆에서 앞으로 비스듬히 내민 칼. */
const poised = steel(['l.....', 'wl....', '.wl...', '..wlg.', '...mG.', '..g.u.', '.....r']);
const level = steel(['ll.......g..', '.wwllllllGuu', '...mmwwwwg..']);
const fan = steel(['l.......', 'wl......', '.wl.....', '..wll...', '...mwl.g', '....mwG.', '......gu', '.......r']);

export const twinBladesHero = {
  ...walk((facing, step, bob) => {
    const body = inked(...torso(figure, facing, step), [head[facing], 0, 1 + bob]);
    const [left, right] = step === 0 ? [0, 0] : step === 1 ? [-1, 1] : [1, -1];
    if (facing === 'side') {
      return [
        armed([poised.flipX(), 10, 13 + left], [fist, 10, 17 + left]),
        body,
        armed([poised, 0, 14 + right]),
        inked([fist, 3, 18 + right]),
      ];
    }
    return [
      body,
      armed([upright, 0, 8 + left], [upright.flipX(), 13, 8 + right]),
      inked([fist, 1, 17 + left], [fist, 13, 17 + right]),
    ];
  }),
  attack: {
    down: strike(
      inked(...torso(figure, 'down', 0), [head.down, 0, 1]),
      armed([fan.flipY(), -6, 15], [fan.flipY().flipX(), 14, 15]),
      inked([fist, 1, 15], [fist, 13, 15]),
    ),
    up: strike(
      armed([fan, -5, 7], [fan.flipX(), 13, 7]),
      inked(...torso(figure, 'up', 0), [head.up, 0, 1]),
      inked([fist, 1, 14], [fist, 13, 14]),
    ),
    side: strike(
      inked([figure.legs.lunge, 1, 21], [figure.body.sideForward, 2, 14], [head.side, 1, 1]),
      armed([level, -8, 18]),
      armed([fan, -4, 8]),
      inked([fist, 3, 14], [fist, 3, 18]),
    ),
  },
};
