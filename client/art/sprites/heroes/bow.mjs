import { sprite } from '../../lib/canvas.mjs';
import { forged } from './arms.mjs';
import { bySkin, inked, strike, walk } from './figure.mjs';

/** 활을 든 자세: 활을 곁에 들고 등에 화살통을 멘다. 쏠 때는 시위를 끝까지 당긴다. */
const forge = forged(({ blade, trim, wrap, string, gem, tier }) => {
  // 활대는 재료의 색, 줌통은 끈의 색이다. 넷째 단계부터 줌통에 보석이 박히고 화살깃이 끈의 색을 따른다.
  const fletch = tier > 3 ? wrap[1] : 'red2';
  const gear = (rows) =>
    sprite(rows, {
      l: blade[0], b: blade[2], g: trim[1], r: wrap[1], d: wrap[2], j: tier > 3 ? gem : wrap[1], n: string,
      x: 'paper3', w: 'blue5', m: 'blue3', u: 'wood4', q: 'wood1', Q: 'wood2', f: fletch,
    });
  const bow = gear([
    'gl..', '.lb.', '..lb', '..lb', '..lb', '..lb', '.rjd', '.rrd', '..lb', '..lb', '..lb', '..lb', '.lb.', 'gb..',
  ]);
  /** 옆모습에서는 눈을 가리지 않게 조금 짧게 든다. */
  const shortBow = gear(['gl..', '.lb.', '..lb', '..lb', '.rrd', '.rrd', '..lb', '..lb', '.lb.', 'gb..']);
  const quiver = gear(['f.x.f', 'x.f.x', 'QqQqQ', '.Qqq.', '.Qqq.', '.Qqq.', '.ggg.']);
  const quiverBack = gear(['f.x...', 'x.f.f.', '.QQ.x.', '.QqQq.', '..Qqqq', '..QqqQ', '...Qqq', '...ggg']);

  const drawnSide = gear([
    '..lg.......',
    '.lb.n......',
    '.lb..n.....',
    'lb....n....',
    'lb.....n...',
    'lb......n..',
    'rr.......n.',
    'rd.......n.',
    'lb......n..',
    'lb.....n...',
    'lb....n....',
    '.lb..n.....',
    '.lb.n......',
    '..bg.......',
  ]);
  const arrowSide = gear(['.w............f', 'wmuuuuuuuuuuuxf', '.m............f']);
  const drawnDown = gear([
    '.......n.......',
    '......n.n......',
    '....nn...nn....',
    'g.nn.......nn.g',
    'lbb.........bbl',
    '..lbbb.r.bbbb..',
    '.....bbrrb.....',
  ]);
  /** 머리 위로 당긴 활. 쓰개에 가리지 않게 더 넓다. */
  const drawnUp = gear([
    '........rrrr........',
    '.....lbbbrrbbbl.....',
    '..lbbb........bbbl..',
    '.lb..............bl.',
    'gb................bg',
    '.nn..............nn.',
    '...nnn........nnn...',
  ]);
  const arrowDown = gear(['f.f', 'fxf', '.u.', '.u.', '.u.', '.u.', '.u.', 'www', '.m.']);
  return {
    bow, bowBack: bow.flipX(), shortBow, shortBowBack: shortBow.flipX(), quiver, quiverBack,
    drawnSide, arrowSide, drawnDown, drawnUp, arrowDown, arrowUp: arrowDown.flipY(),
  };
});
const hands = bySkin((skin) => sprite(['Ls', 'sS'], skin));

export function bowRig(person, arms) {
  const fist = hands(person);
  const { armed } = arms;
  const {
    bow, bowBack, shortBow, shortBowBack, quiver, quiverBack, drawnSide, arrowSide, drawnDown, drawnUp, arrowDown, arrowUp,
  } = forge(arms);
  return {
    ...walk((facing, step, bob) => {
      const swing = step === 1 ? 1 : 0;
      const body = inked(...person.parts(facing, step, { dx: facing === 'down' ? 0 : 1, bob }));
      if (facing === 'up') return [body, inked([quiverBack, 6, 12 + bob]), armed([bowBack, 0, 8 + swing])];
      if (facing === 'side') return [inked([quiver, 11, 13 + bob]), body, armed([shortBowBack, 0, 13 + bob - swing])];
      return [inked([quiver, 0, 11 + bob]), body, armed([bow, 12, 8 + swing])];
    }),
    attack: {
      down: strike(
        inked(...person.parts('down', 0)),
        armed([drawnDown, 0, 15]),
        armed([arrowDown, 6, 14]),
        inked([fist, 7, 14]),
      ),
      up: strike(
        armed([drawnUp, -2, 1]),
        armed([arrowUp, 6, 0]),
        inked(...person.parts('up', 2, { bob: 1 })),
        inked([quiverBack, 5, 13]),
      ),
      side: strike(
        inked([quiver, 11, 13]),
        inked(...person.parts('side', 1, { pose: { legs: ['sideWide', 1], body: ['sideForward', 1] }, headX: 1, headY: 1 })),
        armed([drawnSide, -7, 9]),
        armed([arrowSide, -11, 14]),
        inked([fist, -7, 15], [fist, 3, 15]),
      ),
    },
  };
}
