import { Canvas, sprite } from '../../lib/canvas.mjs';
import { ball, besideShield, folded, framed, graded, inFront, mirrored } from './common.mjs';

/**
 * 은빛은 은십자와 검붉은 가죽, 그리핀은 금빛 날개와 부리.
 * 재료 색: 날 l w d, 자루 h H, 바탕 f F, 시위 s. 은빛은 장식 G g, 은줄 S, 보석의 빛 E.
 * 그리핀은 깃 A a b B, 부리 Y y, 머리 W v, 눈 k.
 */
const SILVER = {
  l: 'paper3', w: 'stone3', d: 'stone1', h: 'red0', H: 'red1', f: 'red1', F: 'red0', s: 'paper1',
  G: 'paper3', g: 'stone2', S: 'stone3', E: 'red3',
};
const GRIFFIN = {
  l: 'paper3', w: 'paper1', d: 'stone2', h: 'blue1', H: 'blue2', f: 'blue2', F: 'blue1', s: 'paper2',
  A: 'gold3', a: 'gold2', b: 'gold1', B: 'wood2', Y: 'gold2', y: 'gold1', W: 'paper3', v: 'paper1', k: 'ink',
};

const glaives = {
  a: sprite(
    [
      '................',
      '..............l.',
      '............lwl.',
      '...........lwwl.',
      '..l.......lwdwl.',
      '..wl.....lwdwwl.',
      '..dwl...lwdwwl..',
      '...dwwwlwdwwwl..',
      '....dddwdwwwl...',
      '.....gGwwwll....',
      '....hHgG........',
      '...hH..gG.......',
      '..hS....g.......',
      '.hH.............',
      '.S..............',
      '................',
    ],
    SILVER,
  ),
  b: sprite(
    [
      '................',
      '.............l..',
      '..A........dwl..',
      '..AA......dwwl..',
      '..baA....dwwwl..',
      '.A.baA..dwwwl...',
      '.AAbaAAdwwwwl...',
      '..baAaaBddwl....',
      '.AAbaaYWWWB.....',
      '..aaaBWWkYY.....',
      '....bHvWyYYY....',
      '....hH..y.Y.....',
      '...hH...........',
      '..hH............',
      '.hH.............',
      '................',
    ],
    GRIFFIN,
  ),
};

const katanas = {
  a: sprite(
    [
      '................',
      '..............l.',
      '.............lw.',
      '............lwd.',
      '...........llwd.',
      '..........llwd..',
      '.........llwd...',
      '........llwd....',
      '..GG...llwd.....',
      '..gSG.llwd......',
      '....SGlwd.......',
      '....HSGd........',
      '...HhggS........',
      '..Hh...gSG......',
      '.Gg.....gg......',
      '................',
    ],
    SILVER,
  ),
  b: sprite(
    [
      '................',
      '..............l.',
      '.............lw.',
      '............lwd.',
      '...........lwd..',
      '...A......lwd...',
      '...AA....lwd....',
      '.A.aAA..lwd.....',
      '.AAbaAAlwd......',
      '..aAbaAwd.......',
      '...aabYYd.......',
      '....bHYyAA......',
      '...hH.yaaAA.....',
      '..hH...baA......',
      '.YH.....aA......',
      '................',
    ],
    GRIFFIN,
  ),
};

const twins = {
  a: mirrored(
    [
      '........',
      '.l......',
      '.wl.....',
      '.dwl....',
      '..dwl...',
      '...dwl..',
      '....dwl.',
      '.....dwl',
      '......dw',
      '..Sg..lw',
      '...Sglwd',
      '....Sgd.',
      '...HhSg.',
      '..Hh....',
      '.Gh.....',
      '........',
    ],
    SILVER,
  ),
  b: mirrored(
    [
      '........',
      '.l......',
      '.wl.....',
      '.dwl....',
      '..dwl...',
      '...dwl..',
      '....dwl.',
      '.A...dwl',
      '.AA...dw',
      '.aAA..lw',
      '.AaaYlwd',
      '..abYyd.',
      '...Hhyb.',
      '..Hh....',
      '.Yh.....',
      '........',
    ],
    GRIFFIN,
  ),
};

const towers = {
  a: sprite(
    [
      '................',
      '..lll..ll..lll..',
      '..lwwllwwllwwd..',
      '..lFFFFGGFFFFd..',
      '..lffffGGffffd..',
      '..lfffGGGGfffd..',
      '..lGGGGEHGGGgd..',
      '..lggggHhggggd..',
      '..lfffgGggfffd..',
      '..lffffGgffffd..',
      '..wffffGgffffd..',
      '...wfffGgfffd...',
      '....wffGgffd....',
      '.....wwwwdd.....',
      '.......dd.......',
      '................',
    ],
    SILVER,
  ),
  b: sprite(
    [
      '................',
      '.A....aAAa....A.',
      '.AA.aAAffAAa.Aa.',
      '.aAAAffffffaAab.',
      '.aaAafWWWWfaAab.',
      '.AaAfWWWWWWfaab.',
      '.aAafkkWWkkfaab.',
      '..aafWkYYkWfab..',
      '.AaafWYYYyWfaab.',
      '.aAafvYYyyvfabb.',
      '..aafvYyyyvfab..',
      '...aafFyyFFab...',
      '....aaFyyFab....',
      '.....aaFFbb.....',
      '......abbb......',
      '................',
    ],
    GRIFFIN,
  ),
};

const swords = {
  a: sprite(
    [
      '................',
      '.............ll.',
      '............lwd.',
      '...........lwd..',
      '..........lwd...',
      '.........lwd....',
      '........lwd.....',
      '.......lwd......',
      '......lwd.......',
      '.GG..lwd........',
      '.gGglwd.........',
      '...Ggd..........',
      '..hHGg..........',
      '.hH..gg.........',
      '.Sd.............',
      '................',
    ],
    SILVER,
  ),
  b: sprite(
    [
      '................',
      '.............ll.',
      '............lwd.',
      '.A.........lwd..',
      '.AA.......lwd...',
      '..aA.....lwd....',
      '.AaaA...lwd.....',
      '.AAaA..lwd......',
      '..aAaAlwd.......',
      '.AAaaYwd........',
      '..baaYY.........',
      '....hYy.........',
      '...hH...........',
      '.yhH............',
      '.Yy.............',
      '................',
    ],
    GRIFFIN,
  ),
};
const bucklers = {
  a: sprite(['.SSSSS.', 'SHHGHhg', 'SGGGGGg', 'SHHGHhg', 'gHHGHhg', '.gHGhg.', '..ggg..'], SILVER),
  b: sprite(['A..aa..A', 'AaWWWWaA', 'aWWWWWWb', 'akkWWkkb', 'aWkYYkWb', '.aWYyvb.', '.aaYybb.', '..ayyb..', '...yy...'], GRIFFIN),
};

const staffs = {
  a: sprite(
    [
      '................',
      '.......lllll....',
      '.....llwwwwwl...',
      '....lwwd..dwwl..',
      '....lwd....dwl..',
      '....lwd.EH.dwl..',
      '....lwwwHh.dwl..',
      '.....ddd..dwl...',
      '.........dwwl...',
      '......GGdwwl....',
      '.....dwGgwd.....',
      '....dlwgg.......',
      '...hHh..........',
      '..dlw...........',
      '.dlw............',
      '................',
    ],
    SILVER,
  ),
  b: sprite(
    [
      '................',
      '.........A..A...',
      '.......WWWA.aA..',
      '......WWWWWaaA..',
      '....YYkkWWWWaa..',
      '...YYYWkWWWWaAA.',
      '...YyyyWWWWvaa..',
      '...y..vWWWvaAA..',
      '.......vWvaaa...',
      '......hYYYyb....',
      '.....hHhyy......',
      '....yYy.........',
      '...hHh..........',
      '..hHh...........',
      '.hHh............',
      '................',
    ],
    GRIFFIN,
  ),
};

const HALF_BOW = {
  a: [
    '................',
    '.G..............',
    '.GG.llll........',
    '..gllwwwll......',
    '........dEEH....',
    '..........H.....',
  ],
  b: [
    '................',
    '.AA..AA...A.....',
    '..AA..AAA.AAA...',
    '..yAAAbaAAbaAA..',
    '....yYyybaaaA...',
    '........yYYH....',
    '.........H......',
  ],
};
/** 시위와 활대, 그 위에 얹은 화살. */
const bow = (rows, colors, shade, { shaft, tip, fletching }) =>
  new Canvas(16, 16)
    .line(3, 4, 11, 12, colors.s)
    .blit(folded(rows, colors, shade))
    .line(4, 11, 11, 4, shaft)
    .map(...tip, 12, 1)
    .map(...fletching, 1, 11);
const bows = {
  a: bow(HALF_BOW.a, { ...SILVER, E: 'red2' }, { l: 'stone3', w: 'stone2', G: 'stone3', E: 'red1' }, {
    shaft: 'paper1',
    tip: [['..s', 'ss.', 'ts.'], { t: 'stone3', s: 'paper3' }],
    fletching: [['..f', '.fd', '.d.'], { f: 'red2', d: 'red1' }],
  }),
  b: bow(HALF_BOW.b, GRIFFIN, { A: 'gold2', a: 'gold1' }, {
    shaft: 'wood3',
    tip: [['..', 'ts', 'tt'], { t: 'paper1', s: 'paper3' }],
    fletching: [['.f..', 'fff.', '.ffd', '..d.'], { f: 'paper3', d: 'stone3' }],
  }),
};

const orbs = {
  // 은십자를 세우고 가운데에 가죽띠를 두른 유리 구슬
  a: ball(['blue1', 'blue2', 'blue3', 'blue4', 'blue5', 'blue5', 'paper3'], 7, 8, 5.4, 4.6).map(
    [
      '.......G........',
      '......GGG.......',
      '.......G........',
      '.......G........',
      '................',
      '.....GG.........',
      '....GG..........',
      '................',
      '..HEHHHHHHhhh...',
      '................',
      '................',
      '................',
      '................',
      '....nnnnnnn.....',
      '....SSggggd.....',
    ],
    { ...SILVER, n: 'ink3' },
  ),
  b: ball(['blue0', 'blue1', 'blue2', 'blue2', 'blue3'], 7.5, 6.5, 5.6)
    .map(['.GG', 'GG.', 'G..'], SILVER, 4, 3)
    .blit(
      mirrored(
        [
          '........',
          '........',
          '........',
          '........',
          '........',
          '........',
          '........',
          '........',
          '.A......',
          '.AA.....',
          '.aAA...A',
          '..aAA..A',
          '..baaAAa',
          '...baaaa',
          '..aabbba',
          '........',
        ],
        GRIFFIN,
        { A: 'gold2', a: 'gold1', b: 'wood2' },
      ),
    ),
};

const bead = (l, w, d) => sprite(['lw.', 'lwd', '.dd'], { l, w, d });
/** 흰 알 다섯 사이에 작은 붉은 알 넷. 십자가가 매달릴 아래 가운데는 비워 둔다. */
const silverBeads = new Canvas(16, 16);
const [white, red] = [bead('paper3', 'stone3', 'stone1'), sprite(['Ff', 'fF'], { f: 'red1', F: 'red2' })];
for (let i = 0; i < 9; i++) {
  const drop = i % 2 ? red : white;
  const angle = Math.PI / 2 + ((i + 2) / 12) * Math.PI * 2;
  silverBeads.blit(
    drop,
    Math.round(8 + Math.cos(angle) * 5.2 - drop.width / 2),
    Math.round(6.9 + Math.sin(angle) * 4.7 - drop.height / 2),
  );
}
const griffinBeads = new Canvas(16, 16);
const [blue, gold] = [bead('blue4', 'blue2', 'blue1'), bead('gold3', 'gold2', 'gold1')];
[[1, 6], [1, 3], [3, 1], [6, 0], [10, 1], [12, 3], [12, 6]].forEach(([x, y], i) => griffinBeads.blit(i % 2 ? gold : blue, x, y));
const beads = {
  a: silverBeads.blit(framed(sprite(['..GG..', '..Gg..', 'GGGGGg', 'gGGggg', '..Gg..', '..gg..'], SILVER)), 4, 8),
  b: inFront(
    griffinBeads,
    sprite(
      [
        '....WWW..A.',
        '...WWWWWaA.',
        '.YYWkWWWa..',
        'YYYYWWWWaAA',
        'Yyy.WWWvaA.',
        'y...vWvaa..',
        '....yaab...',
      ],
      GRIFFIN,
    ),
    2,
    8,
    'jade2',
  ),
};

const armors = {
  chain_armor: sprite(
    [
      '................',
      '.....lnnnnl.....',
      '..GGw.xnnx.Gww..',
      '.GGwwdlxxldGwwd.',
      '.GwwdHHGSHhdwwd.',
      '.ddddHGGSShdddd.',
      '.lxlxHHGSHhmDmD.',
      '.xlx.HHGSHh.mDm.',
      '.lxl.HHGSHh.DmD.',
      '....bbbBBbbb....',
      '...lxHHHHHhmD...',
      '...xlHHHhHhDm...',
      '..lxlHHHhHhmDm..',
      '..xlxHHHhhhDmD..',
      '..lxlxlxmxmDmD..',
      '................',
    ],
    { ...SILVER, x: 'stone2', m: 'stone3', D: 'stone1', n: 'ink3', b: 'wood0', B: 'gold2' },
  ),
  knight_armor: sprite(
    [
      '................',
      '......GllG......',
      '..lll.lnnw.ddd..',
      '.llwwdGwwGdlwwd.',
      '.lwwwGlGGdGwwdd.',
      '.GGGGlwlwddGggg.',
      '..lw.lwlwdd.wd..',
      '.lw..lwlwdd..wd.',
      '.lw..lwlwdd..wd.',
      '.GG..GGYYgg..gg.',
      '....HHhGgHHh....',
      '....HHhGgHHhF...',
      '...HHhfGgfHHhF..',
      '...HHhfGgfHHhF..',
      '...GGGGGgGGggg..',
      '................',
    ],
    { ...GRIFFIN, G: 'gold2', g: 'gold1', Y: 'gold3', n: 'ink3' },
  ),
};
const accessories = {
  unicorn_horn: sprite(
    [
      '................',
      '.W..............',
      '.Wpp............',
      '..WWw...........',
      '..pppW..........',
      '...WWWpp........',
      '...ppWWWw.......',
      '....WppWWp......',
      '....WWWppWw.....',
      '.....ppWWWpp....',
      '.....WWppWWWm...',
      '......WWWpGgMm..',
      '......wWGGmMMm..',
      '.......gGMMMm...',
      '........mMmm....',
      '................',
    ],
    { W: 'paper3', w: 'paper1', p: 'plum3', g: 'gold1', G: 'gold2', M: 'plum2', m: 'plum1' },
  ),
  hydra_fang: sprite(
    [
      '................',
      '......tTtTTd....',
      '.....tTtTtTTd...',
      '.....TWTTWTTd...',
      '.....WWWWwwgd...',
      '.....WWWWwwgg...',
      '......WWWwwgg...',
      '......WWWwwg....',
      '.....WWWwwgg....',
      '.....WWwwgg.....',
      '....WWwwgg......',
      '...WWwgg........',
      '..Wgg...........',
      '..P.............',
      '.pPp............',
      '................',
    ],
    { t: 'jade3', T: 'jade2', d: 'jade1', W: 'paper3', w: 'paper2', g: 'stone3', P: 'plum3', p: 'plum2' },
  ),
};

const pair = (weapon, { a, b }) => [[`${weapon}_5a`, graded(a, 0)], [`${weapon}_5b`, graded(b, 1)]];

/** 다섯째 땅 서양의 장비. 외곽선까지 두른 완성 아이콘이다. */
export const westGear = Object.fromEntries([
  ...pair('glaive', glaives),
  ...pair('katana', katanas),
  ...pair('twin_blades', twins),
  ...pair('great_shield', towers),
  ...pair('sword_shield', { a: besideShield(swords.a, bucklers.a), b: besideShield(swords.b, bucklers.b) }),
  ...pair('staff', staffs),
  ...pair('bow', bows),
  ...pair('orb', orbs),
  ...pair('beads', beads),
  ['chain_armor', graded(armors.chain_armor, 0)],
  ['knight_armor', graded(armors.knight_armor, 1)],
  ['unicorn_horn', graded(accessories.unicorn_horn, 2)],
  ['hydra_fang', graded(accessories.hydra_fang, 2)],
]);
