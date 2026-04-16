import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { bySkin, inked, strike, walk } from './figure.mjs';

/** 카타나를 든 자세: 칼집을 허리에 비스듬히 차고, 벨 때만 뽑는다. 칼집의 색은 재료의 끈 색이다. */
const forge = forged(({ blade, trim, wrap, grip, gem, tier }) => {
  const steel = (rows) =>
    sprite(rows, {
      l: blade[0], w: blade[1], m: blade[2], g: trim[1], G: trim[0], j: tier > 3 ? gem : wrap[1],
      r: wrap[1], d: wrap[2], x: grip[0], k: grip[1],
    });
  /** 허리에 비스듬히 찬 칼집과 자루. 넷째 단계부터 칼집에 보석을 박는다. */
  const sheathed = steel([
    'xk...........',
    'kxk..........',
    '..xg.........',
    '...Grr.......',
    '....ddjr.....',
    '......ddrr...',
    '........ddrr.',
    '..........ddg',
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
  return {
    sheathed,
    sheathedBack: sheathed.flipX(),
    hip: steel(['xkxG.........', '.kxgrjrr.....', '....dddrrrr..', '.......dddrrg', '..........dd.']),
    slashSide: steel([
      'l................',
      'mll..............',
      '.mwwll...........',
      '..mmwwwllllllg...',
      '....mmmwwwwwwGkxk',
      '........mmmmmg...',
    ]),
    slashDown,
    slashUp: steel([
      '.........l', '........lw', '........lm', '.......lwm', '.......lm.', '......lwm.', '......lm..', '.....lwm..',
      '.....lm...', '....lwm...', '....lm....', '..gGgm....', '...kGg....', '..xk......', '..k.......',
    ]),
  };
});
const hands = bySkin((skin) => sprite(['Ls', 'sS'], skin));

export function katanaRig(person, arms) {
  const fist = hands(person);
  const { armed } = arms;
  const { sheathed, sheathedBack, hip, slashSide, slashDown, slashUp } = forge(arms);
  return {
    ...walk((facing, step, bob) => {
      const body = inked(...person.parts(facing, step, { dx: facing === 'up' ? 0 : -1, bob }));
      if (facing === 'up') return [armed([sheathedBack, 0, 15 + bob]), body];
      if (facing === 'side') return [body, armed([hip, 2, 16 + bob])];
      return [body, armed([sheathed, 2, 15 + bob])];
    }),
    attack: {
      down: strike(inked(...person.parts('down', 0)), armed([slashDown, -9, 14]), inked([fist, 5, 14])),
      up: strike(inked(...person.parts('up', 1, { bob: 1 })), armed([slashUp, 10, 1]), inked([fist, 12, 13])),
      side: strike(
        inked(...person.parts('side', 1, { pose: { legs: ['sideWide', 1], body: ['sideForward', 1] }, headX: 0, headY: 2 })),
        armed([slashSide, -14, 13]),
        inked([fist, 1, 16]),
      ),
    },
  };
}
