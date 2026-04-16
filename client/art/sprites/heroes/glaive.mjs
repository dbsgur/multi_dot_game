import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { bySkin, inked, strike, walk } from './figure.mjs';

/** 언월도를 든 자세: 키만 한 언월도를 곁에 세워 짚고, 벨 때는 두 손으로 크게 휩쓴다. */
const POLE = Array.from({ length: 12 }, (_, i) => (i === 3 || i === 8 ? '.b..' : '.u..'));
const forge = forged(({ blade, haft, trim, wrap, gem, tier }) => {
  // 첫 단계에는 술이 없고, 넷째 단계부터 코등이에 보석이 박히고, 다섯째 단계부터 자루에 테를 두른다.
  const [tassel, shade] = tier > 1 ? [wrap[1], wrap[2]] : [haft[0], haft[1]];
  const steel = (rows) =>
    sprite(rows, {
      l: blade[0], w: blade[1], m: blade[2], n: blade[3], g: trim[1], G: trim[0], j: tier > 3 ? gem : trim[1],
      r: tassel, d: shade, u: haft[0], U: haft[1], b: tier > 4 ? trim[1] : haft[0],
    });
  const glaive = steel(['l...', 'll..', 'mwl.', 'mwwl', 'mwwl', 'nwwl', 'nmwl', '.nw.', '.jG.', '.rr.', '.rd.', ...POLE]);
  const swept = steel([
    '...........................Uu',
    '........................Uuu..',
    '.....................Ubu.....',
    '..........n.......Uuu........',
    '.......mmmng...Uuu...........',
    '....mmwwwwwrjuu..............',
    '.nmwwwwwwwwgr................',
    'mwwwwwwwwl..rd...............',
    '.llwwwwll...r................',
    '...lllll.....................',
  ]);
  const level = steel([
    '........nn.................',
    '..mmmmmmmwgr...............',
    'mmwwwwwwwwjruuuuubuuuuuuUU.',
    '.lwwwwwwwwgr...............',
    '..llwwwwll.................',
    '....llll...................',
  ]);
  return { glaive, glaiveBack: glaive.flipX(), swept, sweptUp: swept.flipY().flipX(), level };
});
const hands = bySkin((skin) => sprite(['Ls', 'sS'], skin));

export function glaiveRig(person, arms) {
  const fist = hands(person);
  const { armed } = arms;
  const { glaive, glaiveBack, swept, sweptUp, level } = forge(arms);
  return {
    ...walk((facing, step, bob) => {
      if (facing === 'up') {
        return [inked(...person.parts('up', step, { dx: 1, bob })), armed([glaiveBack, 1, 1 + bob]), inked([fist, 3, 17 + bob])];
      }
      return [inked(...person.parts(facing, step, { dx: -1, bob })), armed([glaive, 11, 1 + bob]), inked([fist, 11, 17 + bob])];
    }),
    attack: {
      down: strike(
        inked(...person.parts('down', 1, { bob: 1 })),
        armed([swept, -11, 13]),
        inked([fist, 5, 16], [fist, 11, 14]),
      ),
      up: strike(armed([sweptUp, -2, 0]), inked(...person.parts('up', 2, { bob: 1 }))),
      side: strike(
        inked(...person.parts('side', 1, { pose: { legs: ['lunge', 1], body: ['sideForward', 2] }, headX: 1, headY: 1 })),
        armed([level, -14, 15]),
        inked([fist, 2, 16], [fist, 8, 16]),
      ),
    },
  };
}
