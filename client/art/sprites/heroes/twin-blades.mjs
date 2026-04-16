import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { bySkin, inked, strike, walk } from './figure.mjs';

/** 조선쌍칼을 든 자세: 짧은 칼을 양손에 세워 들고, 벨 때는 두 칼을 부채처럼 펼친다. */
const forge = forged(({ blade, haft, trim, wrap, gem, tier }) => {
  // 첫 단계에는 자루 끝의 술이 없고, 넷째 단계부터 코등이 가운데에 보석이 박힌다.
  const steel = (rows) =>
    sprite(rows, {
      l: blade[0], w: blade[1], m: blade[2], g: trim[2], G: tier > 3 ? gem : trim[1], u: haft[2],
      r: tier > 1 ? wrap[1] : haft[1],
    });
  /** 위로 세워 든 짧은 칼. 화면 왼쪽 손 기준이고 오른쪽은 뒤집어 쓴다. */
  const upright = steel(['l..', 'lw.', 'lw.', '.lw', '.lw', '.lw', '.lw', '.lw', 'gGg', '.u.', '.r.']);
  /** 옆에서 앞으로 비스듬히 내민 칼. */
  const poised = steel(['l.....', 'wl....', '.wl...', '..wlg.', '...mG.', '..g.u.', '.....r']);
  const fan = steel(['l.......', 'wl......', '.wl.....', '..wll...', '...mwl.g', '....mwG.', '......gu', '.......r']);
  const fanDown = fan.flipY();
  return {
    upright,
    uprightRight: upright.flipX(),
    poised,
    poisedBack: poised.flipX(),
    level: steel(['ll.......g..', '.wwllllllGuu', '...mmwwwwg..']),
    fan,
    fanRight: fan.flipX(),
    fanDown,
    fanDownRight: fanDown.flipX(),
  };
});
const hands = bySkin((skin) => sprite(['Ls', 'sS'], skin));

export function twinBladesRig(person, arms) {
  const fist = hands(person);
  const { armed } = arms;
  const { upright, uprightRight, poised, poisedBack, level, fan, fanRight, fanDown, fanDownRight } = forge(arms);
  return {
    ...walk((facing, step, bob) => {
      const body = inked(...person.parts(facing, step, { bob }));
      const [left, right] = step === 0 ? [0, 0] : step === 1 ? [-1, 1] : [1, -1];
      if (facing === 'side') {
        return [
          armed([poisedBack, 10, 13 + left], [fist, 10, 17 + left]),
          body,
          armed([poised, 0, 14 + right]),
          inked([fist, 3, 18 + right]),
        ];
      }
      return [
        body,
        armed([upright, 0, 8 + left], [uprightRight, 13, 8 + right]),
        inked([fist, 1, 17 + left], [fist, 13, 17 + right]),
      ];
    }),
    attack: {
      down: strike(
        inked(...person.parts('down', 0)),
        armed([fanDown, -6, 15], [fanDownRight, 14, 15]),
        inked([fist, 1, 15], [fist, 13, 15]),
      ),
      up: strike(
        armed([fan, -5, 7], [fanRight, 13, 7]),
        inked(...person.parts('up', 0)),
        inked([fist, 1, 14], [fist, 13, 14]),
      ),
      side: strike(
        inked(...person.parts('side', 1, { pose: { legs: ['lunge', 1], body: ['sideForward', 2] }, headX: 1, headY: 1 })),
        armed([level, -8, 18]),
        armed([fan, -4, 8]),
        inked([fist, 3, 14], [fist, 3, 18]),
      ),
    },
  };
}
