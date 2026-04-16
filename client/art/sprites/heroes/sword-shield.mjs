import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { bySkin, inked, strike, walk } from './figure.mjs';

/** 칼과 방패를 든 자세: 십자를 새긴 둥근 방패를 앞에 들고 곧은 칼을 세운다. 방패의 테는 날의 색, 바탕과 십자는 재료를 따른다. */
const forge = forged(({ blade, haft, trim, face, gem, tier }) => {
  // 넷째 단계부터 방패 한가운데와 코등이에 보석이 박힌다.
  const jewel = tier > 3 ? gem : trim[1];
  const gear = (rows) =>
    sprite(rows, {
      l: blade[0], w: blade[1], m: blade[2], g: trim[2], G: trim[1], H: trim[0], u: haft[2], j: jewel,
      p: blade[1], e: blade[2], E: blade[3], f: face[0], b: face[1], B: face[2],
    });
  const chop = gear(['......g..', '.....gGu.', '....lwjg.', '...lwm.g.', '..lwm....', '.lwm.....', 'lwm......', 'lm.......']);
  return {
    round: gear(['..ppee..', '.pfHGbE.', 'pffHGbbE', 'pHHHjGGE', 'eGGjGggE', 'efbGgbBE', '.EbGgBE.', '..EEEE..']),
    roundEdge: gear(['.pe.', 'pfbE', 'pfbE', 'HGgE', 'HGgE', 'pfbE', 'pfbE', '.EE.']),
    upright: gear(['.l.', 'lw.', 'lw.', 'lw.', 'lw.', 'lw.', 'lw.', 'lw.', 'gjg', '.u.', '.G.']),
    level: gear(['............g..', '.llllllllll.G..', 'lwwwwwwwwwwwjuG', '.mmmmmmmmmm.G..', '............g..']),
    chop,
    chopUp: chop.flipX().flipY(),
  };
});
const hands = bySkin((skin) => sprite(['Ls', 'sS'], skin));

export function swordShieldRig(person, arms) {
  const fist = hands(person);
  const { armed } = arms;
  const { round, roundEdge, upright, level, chop, chopUp } = forge(arms);
  return {
    ...walk((facing, step, bob) => {
      const body = inked(...person.parts(facing, step, { dx: facing === 'side' ? -1 : 0, bob }));
      const swing = step === 0 ? 0 : step === 1 ? 1 : -1;
      if (facing === 'up') {
        return [armed([roundEdge, 0, 14 + bob]), body, armed([upright, 13, 8 + swing]), inked([fist, 13, 16 + swing])];
      }
      if (facing === 'side') {
        return [armed([upright, 13, 6 + swing]), body, inked([fist, 12, 14 + swing]), armed([round, 1, 14 + bob])];
      }
      return [body, armed([upright, 1, 8 + swing]), inked([fist, 1, 16 + swing]), armed([round, 8, 14 + bob])];
    }),
    attack: {
      down: strike(
        inked(...person.parts('down', 0)),
        armed([round, 9, 13]),
        armed([chop, -5, 15]),
        inked([fist, 1, 16]),
      ),
      up: strike(armed([roundEdge, -1, 13]), armed([chopUp, 13, 2]), inked(...person.parts('up', 2, { bob: 1 }))),
      side: strike(
        armed([round, 9, 13]),
        inked(...person.parts('side', 1, { pose: { legs: ['lunge', 1], body: ['sideForward', 2] }, headX: 1, headY: 1 })),
        armed([level, -12, 15]),
        inked([fist, 2, 16]),
      ),
    },
  };
}
