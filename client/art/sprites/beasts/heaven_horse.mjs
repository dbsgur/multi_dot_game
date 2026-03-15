import { Canvas, sprite } from '../../lib/canvas.mjs';

const stack = (width, height, ...layers) => {
  const canvas = new Canvas(width, height);
  for (const [layer, dx = 0, dy = 0] of layers) canvas.blit(layer, dx, dy);
  return canvas;
};
const inked = (layer) => stack(layer.width + 2, layer.height + 2, [layer, 1, 1]).outline('ink');

const HORSE = {
  W: 'paper3', w: 'blue5', s: 'blue4', S: 'blue3', k: 'ink', n: 'stone2', r: 'rose',
  M: 'blue4', m: 'blue3', D: 'blue2', g: 'gold2', G: 'gold1', c: 'paper3', C: 'blue5', e: 'blue4',
};
// 깃 사이는 몸의 그늘보다 한 단계 짙어야 흰 구름 위에서도 깃이 갈라져 보인다.
const FEATHER = { ...HORSE, s: 'blue3' };
const FAR = { ...HORSE, W: 'blue4', w: 'blue3', s: 'blue2' };
const horse = (rows, colors = HORSE) => sprite(rows, colors);

const trunk = [
  '.....W.mW...............',
  '.....WwmWmm.............',
  '....mMmwwmMm............',
  '...WWDmWwwmMmD..........',
  '..WWWWWWwwDmMmD.........',
  '.WWWkkWWwwsDmMmm........',
  'WWWWkWWwwssDmMmD........',
  'nWWWWwwwsssDmmMmm.......',
  'rWWwws..WWwwDmMmDWWWW...',
  '.sss....WWWWwDmDWWWWWWw.',
  '........WWWWWwwWWWWWWWws',
  '........WWWWWWwwWWWWWWws',
  '........WWWWWWWwwWWWWwss',
  '.........WWWWWWwwwWWWwss',
  '.........wWWWwwsssswWwsS',
  '..........swwsS...sWWwsS',
];
const legs = [
  [
    '.......wWWws.sS...wWwsSs..',
    '.....wWWws...sS...wWws.sS.',
    '....WWws.....sS..wWws...sS',
    '....Wws......sS..Wws....sS',
    '.....Ws.....sS...Wws...sS.',
    '.....gG.....sS...Ws....sS.',
    '............GG...gG....GG.',
  ],
  [
    '.........WWws.sSs.wWwsSs..',
    '.........Wws...sSs.wWwsS..',
    '.........Wws....sS..wWwS..',
    '........Wws.....sS...Wws..',
    '........Wws....sS...sWws..',
    '........Ws.....GG..sSWs...',
    '........gG.........GGgG...',
  ],
];
const tail = [
  '.mM.....', 'mMMm....', '.mMMmm..', '..mMMmm.', '..DmMMm.', '...DmMMm', '...DmmMm', '....DmMm', '....DmMD', '...DmmD.', '...mmD..', '..mD....',
];
const wings = [
  [
    '.............WWWWW',
    '..........WWWWwws.',
    '........WWWwwwss..',
    '......WWWwwwssWWWW',
    '.....WWwwwssWWwws.',
    '....WWwwwsWWwwss..',
    '...WWwwwsWwwwsWWW.',
    '...WwwwsWwwwsWws..',
    '..WWwwsWwwwsWws...',
    '..WwwwsWwwsWwss...',
    '..WwwsWwwsWws.....',
    '..WwwsWwwsWs......',
    '..WwwwWwwss.......',
    '...wwwwwws........',
    '....wwwww.........',
  ],
  [
    '.....WWWWWW.......',
    '...WWWwwwwWWWW....',
    '..WWwwwwwwwwwWWWW.',
    '..WwwwsssswwwwwwWW',
    '.WWwwsWWWWssswwws.',
    '.WwwsWWwwwWWwsss..',
    '.WwwsWwwsswwwWWWW.',
    '.WwwwsWwwwssswwws.',
    '.WwwwwsWWwwwwsss..',
    '..WwwwwsWwwwwWW...',
    '..WwwwwwsWwwwws...',
    '...wwwwwwsWwss....',
    '....wwwwwwss......',
  ],
];
const puffs = [
  ['..cc..ccc..', '.cccCcccCCe', '.eCe.eCCe..'],
  ['.ccc..cc...', 'cccCCccCCe.', '.eCCe.eCCe.'],
];

function pegasus(step) {
  const wingY = step ? 4 : 0;
  return stack(32, 30,
    [inked(horse(puffs[step])), step ? 5 : 8, 25],
    [inked(horse(puffs[1 - step])), 17, 25],
    ...(step ? [] : [[inked(horse(wings[0], FAR)), 7, 1]]),
    [inked(horse(tail)), 22, 10 + step],
    [inked(stack(27, 24, [horse(trunk)], [horse(legs[step]), 0, 16])), 0, 3],
    [inked(horse(wings[step], FEATHER)), 12, wingY],
    [horse(['.wwww', 'WWWww']), 16, 15 + step * 2],
  );
}

export const beasts = { pegasus: [pegasus(0), pegasus(1)] };
