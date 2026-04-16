import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { bare, bySkin, inked, strike, walk } from './figure.mjs';

/** 오브를 든 자세: 구슬이 곁에 떠다니고, 쏠 때는 구슬이 밝아지며 손끝에 검은 탄이 맺힌다. 구슬과 빛의 색은 재료를 따른다. */
const forge = forged(({ orb: ramp, halo: veil, trim, tier }) => {
  const glass = (rows) =>
    sprite(rows, {
      x: 'paper3', w: ramp[4], b: ramp[3], B: ramp[2], d: ramp[1], D: ramp[0], a: veil ?? 'mist', v: 'plumVeil', n: 'ink',
      p: 'plum3', g: trim[1], G: trim[0],
    });
  // 넷째 단계부터 구슬 아래에 받침이 달린다.
  const orb = glass(tier > 3 ? ['.wbb.', 'wxbBB', 'bxBBd', 'GBBdg', '.gGg.'] : ['.wbb.', 'wxbBB', 'bxBBd', 'bBBdd', '.Bdd.']);
  const halo = glass(['...aaa...', '.aaaaaaa.', '.aaaaaaa.', 'aaaaaaaaa', 'aaaaaaaaa', 'aaaaaaaaa', '.aaaaaaa.', '.aaaaaaa.', '...aaa...']);
  /** 쏘는 동안 안쪽부터 밝아진 구슬. 둘레의 빛은 걷던 때와 같은 크기라 환생 테두리가 구슬에 붙어 돈다. */
  const lit = glass(tier > 3 ? ['.xxw.', 'xxxwb', 'xxwbB', 'GwbBg', '.gGg.'] : ['.xxw.', 'xxxwb', 'xxwbB', 'wwbBd', '.bBd.']);
  /** 손끝에 맺힌 검은 탄. 날아가는 것은 `fx/bolt_orb`가 잇는다. */
  const mote = glass(['.vppv.', 'vpnnpv', 'pnnnnp', 'pnnnnp', 'vpnnpv', '.vppv.']);
  return { orb, halo, lit, mote };
});
const hands = bySkin((skin) => sprite(['Ls', 'sS'], skin));

export function orbRig(person, arms) {
  const fist = hands(person);
  const { armed } = arms;
  const { orb, halo, lit, mote } = forge(arms);
  const floating = (x, y) => [bare([halo, x - 2, y - 2]), armed([orb, x, y])];
  /** 쏠 때도 구슬은 걷던 자리 가까이에 떠 있고 밝아지기만 한다. */
  const charged = (x, y) => [bare([halo, x - 2, y - 2]), armed([lit, x, y])];
  return {
    ...walk((facing, step, bob) => {
      const lift = [0, 1, -1][step];
      const body = inked(...person.parts(facing, step, { bob }));
      return [body, ...floating(facing === 'down' ? 11 : 0, 14 + lift)];
    }),
    attack: {
      down: strike(inked(...person.parts('down', 0)), ...charged(12, 13), bare([mote, 2, 16])),
      up: strike(bare([mote, 10, 0]), inked(...person.parts('up', 2, { bob: 1 })), ...charged(-1, 13)),
      side: strike(
        inked(...person.parts('side', 1, { pose: { legs: ['sideWide', 1], body: ['sideForward', 0] }, headX: 1, headY: 2 })),
        ...charged(-5, 9),
        bare([mote, -6, 16]),
        inked([fist, 0, 17]),
      ),
    },
  };
}
