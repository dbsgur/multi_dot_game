import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { bare, bySkin, inked, strike, walk } from './figure.mjs';

/** 지팡이를 든 자세: 끝이 구부러진 지팡이를 짚고, 쏠 때는 끝의 불씨가 크게 타오른다. 자루와 불씨의 색은 재료를 따른다. */
const POLE = Array.from({ length: 11 }, (_, i) => (i === 2 || i === 7 ? '..bU.' : '..uU.'));
const forge = forged(({ haft, trim, ember, halo, tier }) => {
  // 다섯째 단계부터 자루에 테를 두른다.
  const wood = (rows) =>
    sprite(rows, {
      u: haft[0], U: haft[1], v: haft[2], G: trim[0], g: trim[1], o: trim[2], b: tier > 4 ? trim[1] : haft[0],
      x: ember[0], E: ember[1], e: ember[2], s: ember[3], a: halo ?? 'goldVeil',
    });
  const crook = wood(['.uu..', 'uGgu.', 'uxEgU', 'ueeuU', '.o.uU', '..uU.', ...POLE]);
  return {
    crook,
    crookBack: crook.flipX(),
    bigGlow: wood([
      '...aaaa...', '.aaaaaaaa.', '.aaaaaaaa.', 'aaaaaaaaaa', 'aaaaaaaaaa', 'aaaaaaaaaa', 'aaaaaaaaaa', '.aaaaaaaa.',
      '.aaaaaaaa.', '...aaaa...',
    ]),
    blaze: wood(['..ee..', '.eEEs.', 'eExxEs', 'eExxEs', '.eEEs.', '..ss..']),
    levelPole: wood(['uUuUuUuUuUuUu', 'vvvvvvvvvvvvv']),
    raised: wood(['.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.', '.uU.']),
  };
});
const hands = bySkin((skin) => sprite(['Ls', 'sS'], skin));

export function staffRig(person, arms) {
  const fist = hands(person);
  const { armed } = arms;
  const { crook, crookBack, bigGlow, blaze, levelPole, raised } = forge(arms);
  return {
    ...walk((facing, step, bob) => {
      const lift = step === 1 ? 0 : 1;
      const body = inked(...person.parts(facing, step, { bob }));
      if (facing === 'up') return [body, armed([crookBack, 0, 5 + lift]), inked([fist, 1, 17 + bob])];
      return [body, armed([crook, 11, 5 + lift]), inked([fist, 12, 17 + bob])];
    }),
    attack: {
      down: strike(
        inked(...person.parts('down', 0)),
        bare([bigGlow, 3, 13]),
        armed([blaze, 5, 15]),
        inked([fist, 2, 17], [fist, 12, 17]),
      ),
      up: strike(
        bare([bigGlow, 10, 0]),
        armed([raised, 13, 7]),
        inked(...person.parts('up', 2, { bob: 1 })),
        armed([blaze, 12, 2]),
      ),
      side: strike(
        inked(...person.parts('side', 1, { pose: { legs: ['sideWide', 1], body: ['sideForward', 0] }, headX: 1, headY: 2 })),
        bare([bigGlow, -13, 11]),
        armed([levelPole, -6, 16]),
        armed([blaze, -11, 13]),
        inked([fist, 2, 16], [fist, 6, 16]),
      ),
    },
  };
}
