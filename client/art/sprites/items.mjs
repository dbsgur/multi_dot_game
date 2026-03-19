import { Canvas, sprite } from '../lib/canvas.mjs';
import { colorIndex } from '../palette.mjs';

export const GRADE_OUTLINE = ['ink', 'jade2', 'gold2'];
export const SPARKLE = sprite(['.x.', 'xXx', '.x.'], { x: 'gold3', X: 'paper3' });

/** 옷은 모두 같은 틀에 색과 무늬만 달리 얹는다. */
const garment = (colors, paint = (c) => c) =>
  paint(
    sprite(
      [
        '................',
        '.....cnnnnc.....',
        '...llwcnncwdd...',
        '..lwwwwccwwwdd..',
        '.lwwwwwwcwwwwdd.',
        '.lwwdlwwwcwdwwd.',
        '.lwd.lwwwwcd.dd.',
        '.twt.lwwwwcd.tt.',
        '.....lwwwwcd....',
        '.....bbbBbbb....',
        '.....lwwwBwd....',
        '....lwwwwwwwd...',
        '....lwwwdwwwd...',
        '....lwwwdwwwd...',
        '....tttttttttt..',
        '................',
      ],
      colors,
    ),
  );

/** 앞판 색으로 칠해진 칸 중 test에 걸린 곳만 무늬 색으로 바꾼다. */
const patterned = (face, color, test) => (canvas) => {
  for (let y = 0; y < canvas.height; y++) {
    for (let x = 0; x < canvas.width; x++) if (canvas.get(x, y) === colorIndex(face) && test(x, y)) canvas.set(x, y, color);
  }
  return canvas;
};

const armors = {
  cotton_robe: garment({ c: 'stone3', n: 'ink3', l: 'paper3', w: 'paper2', d: 'paper1', t: 'stone3', b: 'straw2', B: 'straw3' }),
  quilted_robe: garment(
    { c: 'paper2', n: 'ink3', l: 'jade3', w: 'jade2', d: 'jade1', t: 'paper1', b: 'red1', B: 'red2' },
    patterned('jade2', 'jade1', (x, y) => (x + y) % 4 === 0 || (x - y + 16) % 4 === 0),
  ),
  leather_armor: garment(
    { c: 'wood1', n: 'ink3', l: 'wood4', w: 'wood3', d: 'wood2', t: 'wood1', b: 'wood0', B: 'stone3' },
    (c) => c.line(5, 4, 5, 8, 'wood1').line(10, 11, 10, 13, 'wood1').set(3, 4, 'stone3').set(12, 4, 'stone2'),
  ),
  scale_armor: garment(
    { c: 'gold1', n: 'ink3', l: 'blue4', w: 'blue3', d: 'blue2', t: 'gold1', b: 'ink3', B: 'gold2' },
    patterned('blue3', 'blue1', (x, y) => (x + (y % 2) * 2) % 4 === 0 || (y % 2 === 0 && (x + 1) % 4 === 0)),
  ),
  fur_armor: garment(
    { c: 'paper3', n: 'ink3', l: 'blue3', w: 'blue2', d: 'blue1', t: 'paper3', b: 'wood1', B: 'wood3' },
    (c) =>
      c.map(['.xXxxXx.', 'xXxxxxXx', '.xx..xX.'], { x: 'paper3', X: 'paper1' }, 4, 1)
        .map(['XxXxXxXxXx', 'xxxxxxxxxX'], { x: 'paper3', X: 'paper1' }, 4, 13),
  ),
  ebony_armor: garment(
    { c: 'red1', n: 'ink', l: 'stone1', w: 'ink3', d: 'ink2', t: 'red1', b: 'red1', B: 'gold2' },
    patterned('ink3', 'ink2', (x, y) => y % 2 === 1 || (x + y) % 4 === 0),
  ),
};

const accessories = {
  acorn_necklace: sprite(
    [
      '................',
      '....tttTTtt.....',
      '...t.......t....',
      '..t.........t...',
      '..t.........t...',
      '..T.........T...',
      '...t.......t....',
      '....t.kk..t.....',
      '.....CCcck......',
      '....CcCccdc.....',
      '....cdcdcdd.....',
      '....aAAaabb.....',
      '....aAaaabb.....',
      '.....aaabb......',
      '......ab........',
      '................',
    ],
    { t: 'wood2', T: 'wood3', k: 'wood1', c: 'wood2', C: 'wood3', d: 'wood1', a: 'wood4', A: 'wood5', b: 'wood3' },
  ),
  firefly_ring: sprite(
    [
      '................',
      '......vvvv......',
      '.....vGGGGv.....',
      '....vGxxGGgv....',
      '....vGxGGggv....',
      '.....vGGggv.....',
      '....hsjjjjs.....',
      '...hss....ss....',
      '..hs........sd..',
      '..hs........sd..',
      '..hs........sd..',
      '..ss........sd..',
      '...ss......sd...',
      '....sss..ssd....',
      '......dddd......',
      '................',
    ],
    { v: 'jadeVeil', G: 'gold3', x: 'paper3', g: 'leaf4', j: 'jade1', h: 'paper1', s: 'stone2', d: 'stone1' },
  ),
  lantern_charm: sprite(
    [
      '................',
      '.......jj.......',
      '......j..j......',
      '.....jJjjJj.....',
      '......jJJj......',
      '.......jj.......',
      '.....kkkkkk.....',
      '....oGGxGgo.....',
      '....oGxxGgoo....',
      '....oGxGGgoo....',
      '....ooGGggo.....',
      '.....kkkkkk.....',
      '.......rr.......',
      '......RrRd......',
      '......RrRd......',
      '......R.r.......',
    ],
    { j: 'jade2', J: 'jade3', k: 'wood1', o: 'gold1', G: 'gold2', g: 'gold1', x: 'gold3', r: 'red2', R: 'red3', d: 'red1' },
  ),
  cairn_talisman: sprite(
    [
      '................',
      '...pppppppppP...',
      '...prrrrrrrpP...',
      '...pppprpppPP...',
      '...pppsSppppP...',
      '...ppsSSdpppP...',
      '...pppkkkkppP...',
      '...psSSSSddpP...',
      '...ppkkkkkkpP...',
      '...sSSSSSSddP...',
      '...pkkkkkkkkP...',
      '...pppprppppP...',
      '...prrprprrpP...',
      '...prprrrprpP...',
      '...PPPPPPPPPP...',
      '................',
    ],
    { p: 'wood5', P: 'wood4', r: 'red2', s: 'stone3', S: 'stone2', d: 'stone1', k: 'ink3' },
  ),
  imugi_scale: sprite(
    [
      '................',
      '......hhhh......',
      '....hhsssshs....',
      '...hsSsssssss...',
      '..hsSssssssssd..',
      '..hSsssssssssd..',
      '..hssmmmmmmssd..',
      '..hsmmmmmmmmdd..',
      '..ssmmmmmmmmdd..',
      '...smmrrrrmdd...',
      '...ddmroormdd...',
      '....dmroormd....',
      '.....dmooRd.....',
      '......dmmd......',
      '.......dd.......',
      '................',
    ],
    { h: 'stone3', S: 'paper1', s: 'stone2', m: 'stone1', d: 'ink3', r: 'red2', R: 'red2', o: 'gold2' },
  ),
  wish_orb: sprite(
    [
      '................',
      '.....bbbbb......',
      '...bbBBBBBpp....',
      '..bBxxBBBBBpp...',
      '..bxxBBBBBppq...',
      '.bBxBBBpppppqq..',
      '.bBBBBpPPpppqq..',
      '.bBBBpPPPPppqq..',
      '.bBBppPGPPpqqq..',
      '.bBBpppPPpppqq..',
      '..bBpppppppqq...',
      '..cbpppppqqqc...',
      '.cCcqqqqqqqcCc..',
      '.ccCCccqqccCCc..',
      '...cccccccccc...',
      '................',
    ],
    { b: 'blue3', B: 'blue4', x: 'paper3', p: 'plum2', P: 'plum3', G: 'gold3', q: 'plum1', c: 'stone3', C: 'paper2' },
  ),
};

const gourd = (colors) =>
  sprite(
    [
      '................',
      '.......kk.......',
      '......tttt......',
      '.......ww.......',
      '......lwwd......',
      '.....lxwwdd.....',
      '.....lxwwdd.....',
      '......wwdd......',
      '....rrRRrrr.....',
      '....lxwwwwdr....',
      '...lxxwwwwdd....',
      '...lxwwwwwdd....',
      '...lwwwwwwdd....',
      '...wwwwwwddd....',
      '....wwwddd......',
      '................',
    ],
    { k: 'wood1', t: 'wood3', r: 'wood4', R: 'wood5', x: 'paper3', ...colors },
  );

const gold = sprite(
  [
    '................',
    '........yyyy....',
    '......yygggGoo..',
    '.....yggkkggGo..',
    '.....yggkkggGo..',
    '.....yggggggoo..',
    '...yyyyGGGGoo...',
    '.yygggGoooooo...',
    '.yggkkgGo.......',
    '.yggkkgGoyyyy...',
    '.ygggggoyggGoo..',
    '..GGGGooggkkGo..',
    '...oooyyggkkGo..',
    '.......GGggGoo..',
    '.........oooo...',
    '................',
  ],
  { y: 'gold3', g: 'gold2', G: 'gold2', o: 'gold1', k: 'ink' },
);

const drawings = { ...armors, ...accessories };

/** 등급은 외곽선 색으로 구분하고, 희귀는 반짝임을 더한다. */
export function itemIcon(key, grade) {
  const drawing = drawings[key];
  if (!drawing) return undefined;
  const icon = new Canvas(16, 16).blit(drawing).outline(GRADE_OUTLINE[grade]);
  return grade === 2 ? icon.blit(SPARKLE, 13, 0) : icon;
}

export const consumables = {
  hp_potion: gourd({ l: 'red3', w: 'red2', d: 'red1' }).outline('ink'),
  mp_potion: gourd({ l: 'blue4', w: 'blue3', d: 'blue2' }).outline('ink'),
  gold: gold.outline('ink'),
};
