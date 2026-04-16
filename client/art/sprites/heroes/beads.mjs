import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { bySkin, inked, strike, walk } from './figure.mjs';

/** 염주를 든 자세: 굵은 염주를 목에 걸고 맨주먹으로 친다. 알의 색은 재료를 따른다. */
const forge = forged(({ blade, trim, tier }) => {
  const legend = { h: blade[1], b: blade[2], d: blade[3], G: trim[0], g: trim[1] };
  return {
    legend,
    bead: sprite(['hb', 'bd'], legend),
    /** 넷째 단계부터 가슴 한가운데의 알이 금빛 어미 구슬이 된다. */
    mother: sprite(tier > 3 ? ['Gg', 'gb'] : ['hb', 'bd'], legend),
    /** 염주를 감은 손. */
    wrap: sprite(['hbhb', 'bdbd'], legend),
  };
});
/** 목에 건 굵은 염주. 한 알씩 외곽선을 둘러 1배에서도 알이 세어진다. 맨 끝이 가슴 한가운데의 알이다. */
const NECKLACE = {
  down: [[2, 14], [12, 14], [4, 16], [10, 16], [7, 17]],
  up: [[2, 14], [12, 14], [5, 14], [9, 14]],
  side: [[8, 14], [5, 15], [3, 17]],
};
const fists = forged((arms) =>
  bySkin((skin) => {
    const flesh = (rows) => sprite(rows, { ...forge(arms).legend, ...skin });
    return {
      big: flesh(['.LLss.', 'LsLsLs', 'LsSsSS', 'sssSSS', '.SSSS.']),
      side: flesh(['.LLs...', 'LsssbhS', 'sSssdbS', 'SsSSbhS', '.SS....']),
    };
  }),
);

export function beadsRig(person, arms) {
  const fist = fists(arms)(person);
  const { armed } = arms;
  const { bead, mother, wrap } = forge(arms);
  const string = (cells, dx, dy) =>
    cells.map(([x, y], i) => armed([i === cells.length - 1 && cells.length > 4 ? mother : bead, x + dx, y + dy]));
  const dressed = (facing, step, bob, options = {}) => [
    inked(...person.parts(facing, step, { bob, ...options })),
    ...string(NECKLACE[facing], options.dx ?? 0, bob),
  ];
  return {
    ...walk((facing, step, bob) => dressed(facing, step, bob)),
    attack: {
      down: strike(...dressed('down', 0, 0), armed([fist.big, 0, 18])),
      up: strike(armed([fist.big, 12, 5], [wrap, 13, 10]), ...dressed('up', 2, 1)),
      side: strike(...dressed('side', 1, 1, { dx: 1 }), armed([fist.side, -6, 15])),
    },
  };
}
