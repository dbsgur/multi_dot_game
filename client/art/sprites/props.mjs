import { Canvas, outlinedSprite, sprite } from '../lib/canvas.mjs';
import { foliage } from '../lib/shading.mjs';
import { rocks } from './tiles.mjs';

const TREE_WIDTH = 24;
const TREE_HEIGHT = 32;
const treeCanvas = () => new Canvas(TREE_WIDTH, TREE_HEIGHT);

const TRUNK = { k: 'wood0', d: 'wood1', m: 'wood2', l: 'wood3' };
const LEAF_RAMP = ['leaf0', 'leaf1', 'leaf2', 'leaf3', 'leaf4', 'leaf5'];

function broadleaf() {
  const canvas = treeCanvas().map(
    ['.lmmd.', '.lmmd.', '.lmdd.', '.lmdd.', '.lmdd.', 'lmmddk', 'm.md.k'],
    TRUNK,
    9,
    24,
  );
  foliage(
    canvas,
    [
      [12, 9, 7, 7],
      [6.5, 13, 5.5, 5.5],
      [17.5, 13, 5, 5.5],
      [12, 17, 8.5, 6],
      [8.5, 9.5, 5.5, 5],
      [12.5, 13, 6, 5],
    ],
    LEAF_RAMP,
    { seed: 3, exposure: -0.07 },
  );
  return canvas.outline('leaf0');
}

/** 가지가 층층이 퍼진 소나무. */
function pine() {
  const canvas = treeCanvas().map(
    [
      '......lmd...',
      '.....lmd....',
      '....lmd.....',
      '....lmd.....',
      '....lmdd....',
      '.....lmdd...',
      'dm....lmd...',
      '.dmmmmlmd...',
      '......lmd...',
      '.....lmmd...',
      '.....lmmd...',
      '.....lmdd...',
      '.....lmdd...',
      '....lmmdd...',
      '....lmmddk..',
      '...lm.md.k..',
    ],
    { k: 'wood0', d: 'red0', m: 'wood1', l: 'wood2' },
    4,
    15,
  );
  foliage(canvas, [[14, 5, 6.5, 3.6], [10, 6.5, 5, 3]], LEAF_RAMP, { seed: 7, exposure: -0.05 });
  foliage(canvas, [[16.5, 13, 6, 3.4], [7, 12, 6, 3.2], [11, 11, 5, 3]], LEAF_RAMP, { seed: 8, exposure: -0.05 });
  foliage(canvas, [[5.5, 19, 4.6, 2.8]], LEAF_RAMP, { seed: 9, exposure: -0.05 });
  return canvas.outline('leaf0');
}

const DARK_RAMP = ['ink', 'ink2', 'blue0', 'leaf0', 'blue1', 'blue2'];

function darkFir(tiers, seed) {
  const canvas = treeCanvas().map(['.md.', '.md.', '.md.', 'mddk'], { k: 'ink', d: 'ink2', m: 'ink3' }, 10, 27);
  tiers.forEach(([cx, top, width, height], i) => {
    const tier = treeCanvas();
    for (let y = 0; y < height; y++) {
      const half = 0.6 + (width / 2) * ((y + 1) / height);
      for (let x = Math.ceil(cx - half); x <= cx + half; x++) {
        const fringe = y === height - 1 && (x + i) % 3 === 0;
        if (fringe) continue;
        const side = (x - cx) / half;
        const lit = side < -0.25 ? 4 : side < 0.3 ? 3 : 1;
        const streak = (x * 2 + y + seed) % 5 === 0 ? -1 : (x + y * 2 + seed) % 7 === 0 ? 1 : 0;
        const under = y >= height - 2 ? -1 : 0;
        tier.set(x, top + y, DARK_RAMP[Math.max(0, Math.min(5, lit + streak + under))]);
      }
    }
    for (let x = 0; x < TREE_WIDTH; x++) {
      const y = top + height;
      if (tier.get(x, y - 1)) canvas.set(x, y, 'ink');
    }
    canvas.blit(tier);
  });
  return canvas.outline('ink');
}

const DEAD = { k: 'ink2', d: 'ink3', m: 'stone1', l: 'stone2' };
const deadTrees = [
  sprite(
    [
      '........................',
      '........................',
      '..........l.............',
      '..........m......l......',
      '....l.....lm.....m......',
      '....m......m....lm......',
      '....lm.....m....m....l..',
      '.....m....lm...lm...lm..',
      '..l..lm...m....m....m...',
      '..m...m..lm...lm...lm...',
      '..lm..lm.lm...m...lm....',
      '...lm..m.md..lm..lm.....',
      '....lm.lmmd..md.lm......',
      '.....lmmlmd.lmdlm.......',
      '......lmmmdlmddm........',
      '.......lmmmmmdm.........',
      '........lmmmmd..........',
      '........lmmmd...........',
      '.........lmmd...........',
      '.........lmmd....l......',
      '.........lmmd...lm......',
      '.........lmmdd.lm.......',
      '.........lmmmmmm........',
      '.........lmmddd.........',
      '.........lmdmd..........',
      '.........lmdmd..........',
      '.........lmmdd..........',
      '.........lmmmd..........',
      '........lmmmdd..........',
      '........lmmmddk.........',
      '.......lm.md.dk.........',
      '........................',
    ],
    DEAD,
  ).outline('ink2'),
  sprite(
    [
      '........................',
      '........................',
      '........................',
      '........................',
      '.............l..........',
      '.............m..........',
      '.....l......lm..........',
      '.....lm.....m...........',
      '......m....lm....l......',
      '......lm...m....lm......',
      '.......m..lm...lm.......',
      '...ll..lm.lm..lm........',
      '....lmm.m.md.lm.........',
      '......lmmmmdlm..........',
      '........lmmmm...........',
      '.........lmmd...........',
      '.........lmmd...........',
      '..........lmd....ll.....',
      '..........lmmd.lmm......',
      '..........lmmmmm........',
      '.........lmmddd.........',
      '.........lmmd...........',
      '.........lmdd...........',
      '.........lkkd...........',
      '.........lkkd...........',
      '.........lmkd...........',
      '.........lmmd...........',
      '.........lmmdd..........',
      '........lmmmdd..........',
      '........lmmmddk.........',
      '.......lm.md.dk.........',
      '........................',
    ],
    DEAD,
  ).outline('ink2'),
];

const HOUSE = {
  k: 'ink2', d: 'wood0', w: 'wood1', W: 'wood2', p: 'paper1', P: 'paper2', y: 'gold1', g: 'gold2', G: 'gold3',
  s: 'stone1', t: 'stone2', f: 'stone3', l: 'straw3', m: 'straw2', n: 'straw1', h: 'wood5',
};
const EAVES = [
  'mlmmnlmmlmmnmlmm',
  'mnmlmmnmmlmmnmml',
  'nmmnmlmnmmnmlmmn',
  'nwmnnwmmnwnmnnwm',
  'wdnwwdnnwdwnwwdn',
  'ddwdddwwddddddww',
];
const houseFronts = [
  sprite(
    [
      ...EAVES,
      'Wwdddddddddddddd',
      'Wwpppppppppppppp',
      'WwPPwwwwwwwwwPPP',
      'WwPPwGGwGgwgwPPP',
      'WwPPwwwwwwwwwPPP',
      'WwPPwGgwggwywPPP',
      'WwPPwwwwwwwwwPPP',
      'Wwpppppppppppppp',
      'ttfftttfftttfftt',
      'kssskssskssskssk',
    ],
    HOUSE,
  ),
  sprite(
    [
      ...EAVES,
      'Wddddddddddddddw',
      'WwWWWWWwWWWWWWww',
      'WwWGWGWwGWGWgWww',
      'WwWWWWWwWWWWWWww',
      'WwWGWgWwGWgWgWww',
      'WwWWWWWwWWWWWWww',
      'WwWgWgWwgWgWyWww',
      'WwWWWWWwWWWWWWww',
      'tkkkkkkkkkkkkkkt',
      'kfffffffffffffsk',
    ],
    HOUSE,
  ),
];

/** 지붕 꼭대기를 덮는 용마름. 짚을 엇갈려 땋은 띠다. */
const houseRidge = new Canvas(16, 16).map(
  [
    'dddddddddddddddd',
    'lhmlhmnlhmlhmnlh',
    'hmnhmnlhmnhmnlhm',
    'mnlmnlhmnlmnlhmn',
    'nwmnwmnnwmnwmnnw',
    'wwwwwwwwwwwwwwww',
    'n.nn.n.nnn.n.nn.',
  ],
  HOUSE,
);

const FOLK = {
  h: 'ink3', H: 'stone1', L: 'skin3', s: 'skin2', S: 'skin1', e: 'ink', c: 'rose', k: 'ink2',
  Y: 'wood5', y: 'wood4', z: 'wood3', Z: 'wood2', w: 'paper3', W: 'paper1', q: 'stone3',
  j: 'jade2', J: 'jade3', i: 'jade1', r: 'red2', R: 'red3', d: 'red1', D: 'red0',
  a: 'blue1', A: 'blue2', b: 'blue0', m: 'stone2', M: 'stone3', n: 'stone1', g: 'gold2', G: 'gold3', o: 'gold1',
};

/** 보따리를 풀어 놓은 떠돌이 장수. */
const peddler = new Canvas(24, 28)
  .blit(
    sprite(
      [
        '....Rr.rd...',
        '.....rrd....',
        '....RRrrd...',
        '..RRrrrrrdd.',
        '.RRrrrrrrrdd',
        '.RrrrdrrrrdD',
        '.rrrrrdrrrdD',
        '.rrrrrrddddD',
        '..drrrrrddD.',
        '...dddddDD..',
      ],
      FOLK,
    ).outline('ink'),
    12,
    16,
  )
  .blit(outlinedSprite(['.kk.', 'Jjji', 'jjji', 'Jjji', 'jjii', '.ii.'], FOLK, 'ink'), 18, 11)
  .blit(
    sprite(
      [
        '................',
        '................',
        '......YYyy......',
        '.....YYyyyz.....',
        '.....YYyyyz.....',
        '.ww..kkkkkk..ww.',
        'wwWWYYyyyyyzwwWW',
        '.WWYYyyyyyyyzWW.',
        '..zzzzzzzzzzzz..',
        '..hLLssssssSSh..',
        '..hLLesssseSSh..',
        '...LLesssseSS...',
        '...cshhsshhSc...',
        '....sshhhhSS....',
        '....WwwwwwWq....',
        '...jJwwWWwwji...',
        '..jJJjwWWwjjii..',
        '..jJjjjwWjjiji..',
        '..jJijjjjjjiji..',
        '..LsZzzzzzzZsS..',
        '...ijjjjjjjii...',
        '...jjjjijjijii..',
        '....WWq..WWq....',
        '....kkk..kkk....',
        '................',
      ],
      FOLK,
    ).outline('ink'),
    0,
    3,
  );

/** 모루 앞에서 망치를 치켜든 대장장이. */
const smith = new Canvas(24, 28)
  .blit(
    sprite(
      [
        '................',
        '................',
        '.....hhhhhh.....',
        '...hhHHhhhhhh...',
        '..hHHhhhhhhhhh..',
        '..wwwwwwwwwwWW..',
        '..hLLsssssssSh..',
        '..hLhhsssshhSh..',
        '..hLLesssseSSh..',
        '...LLesssseSS...',
        '...shhhsshhhS...',
        '...hhhhkkhhhh...',
        '....hhhhhhhh....',
        '...LshhhhhhSSs..',
        '.LLsWqqhhqqqsSs.',
        '.LssZWqqqqqZsS..',
        '.LsSZZWqqqZZS...',
        '.LsSZZZZZZZZ....',
        '.LsSZzZZZZZZ....',
        '..LsZzZZZZZZ....',
        '...ZZzZZZZZZ....',
        '...aZZZZZZZZb...',
        '....aaa..aab....',
        '....kkk..kkk....',
        '................',
      ],
      FOLK,
    ).outline('ink'),
    3,
    1,
  )
  .blit(
    outlinedSprite(
      ['MMmmmn', 'Mmmmmn', 'mmmmnn', '..yz..', '..yz..', '..yz..', '.Lsz..', '.LsS..', '.LsS..', '..s...'],
      FOLK,
      'ink',
    ),
    16,
    5,
  )
  .blit(
    sprite(
      [
        '..............',
        '...GggooR.....',
        '.MMMMMMMMMMm..',
        '.nMmmmmmmmnn..',
        '...nmmmmnn....',
        '....Mmmn......',
        '...MmmmnnZ....',
        '..zyyyyyzzZ...',
        '..zzzzzzzZZ...',
        '..............',
      ],
      FOLK,
    ).outline('ink'),
    0,
    18,
  );

export const props = {
  tree: [broadleaf(), pine()],
  dark_tree: [
    darkFir([[12, 1, 7, 8], [12, 6, 12, 8], [12, 12, 16, 9], [12, 18, 20, 9]], 0),
    darkFir([[11, 5, 6, 7], [12, 9, 11, 8], [11, 15, 15, 7], [12, 20, 19, 7]], 3),
  ],
  dead_tree: deadTrees,
  rock: rocks,
  house_front: houseFronts,
  house_ridge: [houseRidge],
  shop_npc: [peddler],
  smith_npc: [smith],
};
