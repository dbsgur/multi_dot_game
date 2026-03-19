import { Canvas, sprite } from '../../lib/canvas.mjs';
import { ball, besideShield, folded, graded, mirrored, ring } from './common.mjs';

/** 옥빛은 둥근 옥에 여의구름과 금장식, 청룡은 푸른 비늘에 금빛 뿔과 옥빛 갈기. */
const JADE = {
  x: 'paper3', l: 'jade3', w: 'jade2', d: 'jade1', k: 'leaf0', y: 'gold3', G: 'gold2', g: 'gold1',
  h: 'wood1', H: 'wood2', r: 'red2', R: 'red1', i: 'ink3',
};
const AZURE = {
  x: 'paper3', l: 'blue4', w: 'blue3', d: 'blue2', D: 'blue1', k: 'blue0', y: 'gold3', G: 'gold2', g: 'gold1',
  f: 'jade3', r: 'red2', R: 'red0', i: 'ink', n: 'ink3',
};
const jade = (rows) => sprite(rows, JADE);
const azure = (rows) => sprite(rows, AZURE);

const glaives = [
  jade([
    '................',
    '............lx..',
    '..........dwlx..',
    '.........dwwlx..',
    '....dd...dwwlx..',
    '...dlld.dwwwlx..',
    '..dl..wddwwlx...',
    '..dld.ddwwwlx...',
    '...d..dwwlx.....',
    '.....GGyG.......',
    '.....hHGg.......',
    '....hH..r.......',
    '...hH...rr......',
    '..hH....rr......',
    '.gG.............',
    '................',
  ]),
  azure([
    '................',
    '.............x..',
    '...........wlx..',
    '..........wllx..',
    '.y..y....wlllx..',
    '..G..G..wlllx...',
    '...G.dDGwllx....',
    '....ddDyGlx.....',
    '....dyirrGx.....',
    '....DDDRxyG.....',
    '....GDDDD.......',
    '...dDg..........',
    '..dD............',
    '.dD.............',
    '.G..............',
    '................',
  ]),
];

/** 날을 문 용머리와 자루. 카타나와 칼방패가 함께 쓴다. */
const dragonHilt = azure([
  '.....l...',
  '.y..ldd..',
  '..yldGR..',
  '...GdiRxl',
  '..ffddrrd',
  '...fDDDD.',
  '..Dxf....',
  '.DxD.....',
  '.G.......',
]);
const dragonSword = (x) => {
  const canvas = new Canvas(16, 16).blit(dragonHilt, x, 6);
  ['x', 'w', 'D'].forEach((key, i) => canvas.line(x + 7 + i, 7, x + 13, 1 + i, AZURE[key]));
  return canvas;
};
const katanas = [
  jade([
    '................',
    '.............lx.',
    '............lxw.',
    '...........lxwd.',
    '..........lxwd..',
    '.........lxwd...',
    '........lxwd....',
    '.......lxwd.....',
    '.yG...lxwd......',
    '.GgG.lxwd.......',
    '...yGxwd........',
    '...GyGd.........',
    '...hGyG.yG......',
    '..rh..GGGg......',
    '.hr....gG.......',
    '................',
  ]),
  dragonSword(1),
];

const twins = [
  mirrored([
    '........',
    '.xl.....',
    '.lxl....',
    '.dwxl...',
    '.ddwxl..',
    '..ddwxl.',
    '...ddwxl',
    '....ddwx',
    '.....ddy',
    '.yG..lwG',
    '.GgGlwd.',
    '...yGd.r',
    '..hGyG.r',
    '.hH.G.rr',
    '.l....r.',
    '........',
  ], JADE),
  mirrored([
    '........',
    '.x.....G',
    '.lx...Gy',
    '.dlx..GG',
    '.Ddlx..g',
    '.DDdlx..',
    '...Ddlx.',
    '....Ddlx',
    '.y...Ddw',
    '.yG..xlD',
    '..GGxld.',
    '..fGGd..',
    '.ffDGGy.',
    '..DxD...',
    '.gG.....',
    '........',
  ], AZURE),
];

const towers = [
  jade([
    '................',
    '......lllw......',
    '..ll.lxwwwd.lw..',
    '.lxwllwwwwdlwwd.',
    '.lwwwwwwwwwwwwd.',
    '..lwddddddddwd..',
    '..lwGGddddGGwd..',
    '..lwdGGddGGdwd..',
    '..lwxxkddkxxwd..',
    '..lwddGGGGddwd..',
    '..lwxxddddxxwd..',
    '..lwdxkkkkxdwd..',
    '..lwdkxkkxkdwd..',
    '.lwwddkkkkddwwd.',
    '.lwwwwwwwwwwwwd.',
    '..dd.dwwwwd.dd..',
    '................',
  ]),
  azure([
    '................',
    '.y.y........y.y.',
    '.yGy..llll..yGy.',
    '..GGllwwwwddGG..',
    '.llGGkddddkGGdd.',
    '.lwkkdddddDkkwD.',
    '.lwkGGdddDGGkwD.',
    '.lwkkyidDiykkwD.',
    '.lwkDkdddDkDkdD.',
    '.yGkddlddldDkGy.',
    '.lGGdkDDDDkDGGD.',
    '.lwkrrrrrrrrkdD.',
    '.lwkxrxrrxrxkdD.',
    '.ddkkdddDDDkkdD.',
    '..dddDDDDDDDDD..',
    '................',
  ]),
];

const swordShields = [
  besideShield(
    jade([
      '................',
      '.............xl.',
      '............xlw.',
      '...........xlwd.',
      '..........xlwd..',
      '.........xlwd...',
      '........xlwd....',
      '.......xlwd.....',
      '......xlwd......',
      '.yG..xlwd.......',
      '.GgGxlwd........',
      '...yGwd.........',
      '...GyG..........',
      '..hhGG..........',
      '.rh..G..........',
      '................',
    ]),
    jade([
      '..ll.lw..',
      '.lxlwwwd.',
      'lxlwwwwwd',
      'llwyGGwwd',
      '.wwGiGww.',
      'lwwGGgwdd',
      'wwwwwwwdd',
      '.wwwdddd.',
      '..wd.dd..',
    ]),
  ),
  besideShield(
    dragonSword(0),
    azure([
      '.y.....y.',
      '.GlwwwwG.',
      '.lwdwdwD.',
      'lwdkGkdDl',
      '.wwGyGDD.',
      'lwdkGkdDl',
      '.dDdDdDD.',
      '..DDDDD..',
      '..l...l..',
    ]),
  ),
];

const staves = [
  jade([
    '................',
    '.........llll...',
    '........lxwwwd..',
    '.......lxd..dwd.',
    '.......lw.yG.wd.',
    '.......lw.Gg.wd.',
    '.......wwd..dwd.',
    '......GGwwwwdd..',
    '.....GyG.ddd....',
    '.....HGG........',
    '....hH.rr.......',
    '...hH..rrr......',
    '..hH....r.......',
    '.lw.............',
    '.wd.............',
    '................',
  ]),
  azure([
    '................',
    '.....y...y......',
    '.....Gy..Gy.....',
    '......GlllG.....',
    '.....flllldd.ll.',
    '....fflldyidddd.',
    '.....flddddDDDD.',
    '......ldRrxRyGx.',
    '......GdDRrrGg..',
    '.....yGDDxDDDD..',
    '....Dd..DDDD....',
    '...Dd...........',
    '..Dd............',
    '.Dd.............',
    '.G..............',
    '................',
  ]),
];

const nocked = (bow, string) =>
  new Canvas(16, 16)
    .line(3, 3, 12, 12, string)
    .line(4, 11, 11, 4, 'wood4')
    .blit(bow)
    .map(['.xx', 'lx.'], { x: 'paper3', l: 'gold2' }, 12, 2)
    .map(['.rr', 'rR.', 'r..'], JADE, 2, 11);
const bows = [
  nocked(
    folded(
      [
        '............',
        '..ll.llll...',
        '.lxwlwwwwl..',
        '.lwdwwddwwl.',
        '..ww....dwGG',
        '..........yG',
      ],
      JADE,
      { x: 'jade2', l: 'jade1', d: 'jade3' },
    ),
    'gold3',
  ),
  nocked(
    azure([
      '................',
      '.....yy.........',
      '....G..www......',
      '..lll.wDDDww....',
      '.lwiwwwD.DDGG...',
      '.wwwwD....GyG...',
      '.x.rD......DGw..',
      '..wwD.......Dw..',
      '............Dw..',
      '............Dw..',
      '............Dw..',
      '............w...',
      '............w.f.',
      '............wwf.',
      '.............f..',
      '................',
    ]),
    'paper1',
  ),
];

const orbs = [
  ball(['jade1', 'jade2', 'jade2', 'jade3', 'jade3'], 7.5, 5.9, 5.2).blit(jade([
    '................',
    '................',
    '.....xx.........',
    '....xx..ddd.....',
    '....x..d...d....',
    '......d..d.d....',
    '......d.dd.d....',
    '......dd..dd....',
    '..yG...dddd.GG..',
    '.yggG......GggG.',
    '.GgyG......GygG.',
    '.gGGyGddddGyGGg.',
    '..gGGGyyyyGGGg..',
    '...gg.GGGG.gg...',
    '......gggg......',
    '................',
  ])),
  ball(['gold1', 'gold1', 'gold2', 'gold2', 'gold3'], 5.5, 9, 3.9).map(['xx', 'x.'], AZURE, 4, 7).blit(azure([
    '................',
    '......l.....yy..',
    '......ldd.ldGlf.',
    '......DDDdyiwwf.',
    '......xRrrrdwD..',
    '....iiiixDDwDf..',
    '........iiwwD...',
    '.........iwwDf..',
    '..........iwD...',
    '..........iwDf..',
    '.f........iwD...',
    '.li......iwwDf..',
    '.wwi....iwwD....',
    '..dwiiiiwwDD....',
    '...DdwwdDDD.....',
    '................',
  ])),
];

const jadeBead = jade(['xl.', 'lwd', '.dd']);
const goldBead = jade(['yG.', 'GGg', '.gg']);
/** 셋에 하나가 금빛 알. */
const jadeBeads = ring(Array.from({ length: 8 }, (_, i) => ((i + 1) % 3 ? jadeBead : goldBead)), 5.2);
const beads = [
  jadeBeads.blit(jade(['.xll.', 'xl.ww', 'l...w', 'lw.wd', '.wdd.', '..r..', '.rRr.']), 5, 8),
  azure([
    '................',
    '..x..lw.lw...x..',
    '..xx.wdDwdD.xx..',
    '..lw..DD.DDlw...',
    '..wdD......wdD..',
    '...DD.......DD..',
    '.lw.........lw..',
    '.wdD........wdD.',
    '..DD.y....y..DD.',
    '...lw.y..y.lw...',
    '.xxwdDGddGwdDxx.',
    '.x..DllwwdDD..x.',
    '.....GidiGD.....',
    '.....dlldDD.....',
    '......xrrx......',
    '................',
  ]),
];

const weapons = {
  glaive: glaives, katana: katanas, twin_blades: twins, great_shield: towers, sword_shield: swordShields,
  staff: staves, bow: bows, orb: orbs, beads,
};

const armors = {
  jade_plate_armor: jade([
    '................',
    '.....GiiiiG.....',
    '..lllwGiiGwlll..',
    '.lxwwdkGGkdlwwd.',
    '.GgGgklxwwkgGgG.',
    '.lwwwkwwwdklwwd.',
    '.GgGgkGkkGkgGgG.',
    '.lwwd.lwww.lwwd.',
    '.ddd..wwwd..ddd.',
    '....GGGyyGGG....',
    '...llklwwwklw...',
    '...wwkwwwdkwd...',
    '..GkkGkGGkGkkG..',
    '..lwwklwwwklwd..',
    '..wwdkwwddkwdd..',
    '................',
  ]),
  azure_dragon_armor: azure([
    '................',
    '.y...GnnnnG...y.',
    '.yGllGGnnGGddGy.',
    '.flGldGGGGddGDf.',
    '.fGilldGGdDdiGf.',
    '.llllddddddDDDD.',
    '.xrxlddyGdDDxrx.',
    '.r.r.dyGGGD.r.r.',
    '....lddGGdDD....',
    '....GGGyyGGG....',
    '....ldDdDdDD....',
    '...ldDdDdDdDD...',
    '...dDdDdDdDDD...',
    '..lDdDdDdDdDDD..',
    '..G.GG.GG.GG.G..',
    '................',
  ]),
};

const charms = {
  haetae_bell: sprite([
    '................',
    '......rr........',
    '.....r..r.......',
    '......rr........',
    '...ww.yGg.ww....',
    '..wxwwyGgwwwp...',
    '.wwplljGjjdpwp..',
    '.wpGGljjGGdpwp..',
    '..llxijjixjjdp..',
    '.wllxxgGxxjjdwp.',
    '.wplljGGgjjddpp.',
    '..pxRRRRRRRxdp..',
    '..wwRiiiiiRdwp..',
    '...pjRigyRdpp...',
    '....pdjgjddp....',
    '................',
  ], {
    w: 'paper2', x: 'paper3', p: 'stone3', l: 'jade3', j: 'jade2', d: 'jade1', G: 'gold2', y: 'gold3', g: 'gold1',
    r: 'red2', R: 'red0', i: 'ink',
  }),
  vermilion_feather: sprite([
    '................',
    '..........oy....',
    '........ooyG....',
    '.......ooryrr...',
    '......orGGyGrR..',
    '.....oorGjjGrR..',
    '.....orrGjkGrR..',
    '...o.orryGGrrR..',
    '...oororyrrrRR..',
    '...oorryrr......',
    '...orryrrrRR....',
    '.o..ryrrrRR.....',
    '.oooyrr.........',
    '..oyrrRR........',
    '.yG.............',
    '................',
  ], { o: 'red3', r: 'red2', R: 'red1', G: 'gold2', y: 'gold3', j: 'jade2', k: 'jade1' }),
};

export const eastGear = Object.fromEntries([
  ...Object.entries(weapons).flatMap(([weapon, drawings]) =>
    drawings.map((drawing, grade) => [`${weapon}_4${'ab'[grade]}`, graded(drawing, grade)]),
  ),
  ...Object.entries(armors).map(([key, drawing], grade) => [key, graded(drawing, grade)]),
  ...Object.entries(charms).map(([key, drawing]) => [key, graded(drawing, 2)]),
]);
