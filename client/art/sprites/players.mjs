import { Canvas, sprite } from '../lib/canvas.mjs';

const WIDTH = 16;
const HEIGHT = 24;

/** 부위를 순서대로 겹치고 마지막에 한 번만 외곽선을 두른다. 부위마다 두르면 이음새에 선이 생긴다. */
function assemble(...parts) {
  const canvas = new Canvas(WIDTH, HEIGHT);
  for (const [part, dx, dy] of parts) canvas.blit(part, dx, dy);
  return canvas.outline('ink');
}

const SKIN = { L: 'skin3', s: 'skin2', S: 'skin1', e: 'ink', c: 'rose' };
const STEEL = { x: 'paper3', X: 'blue4', v: 'blue3', V: 'blue2', g: 'gold1', G: 'gold2', u: 'wood1', U: 'wood2' };

const SWORDSMAN = {
  ...SKIN,
  ...STEEL,
  h: 'ink2', H: 'ink3', i: 'stone1',
  r: 'red2', R: 'red3', d: 'red1',
  b: 'blue1', B: 'blue2', D: 'blue0',
  w: 'paper2', W: 'paper1', p: 'paper1', P: 'stone3',
  k: 'wood1', K: 'wood0',
};
const sword = (rows) => sprite(rows, SWORDSMAN);

const swordHead = {
  down: sword([
    '.......iH.......',
    '......iHhh......',
    '.......dr.......',
    '....iiHHhhhh....',
    '...iHHhhhhhhh...',
    '..iHHhhhhhhhhh..',
    '..HHhhHhhhhhhh..',
    '..rRRRrrrrrrrd..',
    '..hLLLssssssSh..',
    '..hLLesssseSSh..',
    '..hLLesssseSSh..',
    '...LcsssssscS...',
    '....LssssSSS....',
  ]),
  up: sword([
    '.......iH.......',
    '......iHhh......',
    '.......dr.......',
    '....iiHHhhhh....',
    '...iHHhhhhhhh...',
    '..iHHhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..rRRRrrrrrrrd..',
    '..HHhhhRrhhhhh..',
    '..HhhhRrdrhhhh..',
    '..hHhhrhhdrhhh..',
    '...hhRhhhhrhh...',
    '....rhhhhhhd....',
  ]),
  side: sword([
    '.........iH.....',
    '........iHhh....',
    '.........dr.....',
    '.....iHHhhhh....',
    '...iiHhhhhhhh...',
    '..iHHhhhhhhhhh..',
    '..HHhhhhhhhhhh..',
    '..RRRrrrrrrrrd..',
    '..LLsssShhhhhh..',
    '..LesssSHhhhhh..',
    '..LesssSHhhhh...',
    '..scsssSShhh....',
    '...sssSSS.......',
  ]),
};
const ribbon = [
  sword(['rr..', '.rd.', '..d.']),
  sword(['rrr.', '..rd', '....']),
  sword(['r...', 'rr..', '.rd.', '..d.']),
];

const swordBody = {
  down: sword([
    '....BBwwWWbD....',
    '...BBbbwWbbDD...',
    '..BBbbbwWbbbDD..',
    '..BbDbbbWbbDbD..',
    '..BbDrRrrrdDbD..',
    '..LsDbbbrdbDsS..',
    '...BbbbbrbbbD...',
  ]),
  downSwing: sword([
    '....BBwwWWbD....',
    '...BBbbwWbbDD...',
    '..BBbbbwWbbbDD..',
    '..BbDbbbWbbDbD..',
    '..LsDrRrrrdDbD..',
    '....BbbbrdbbbD..',
    '...BbbbbrbbDsS..',
  ]),
  up: sword([
    '....BBbbbbbD....',
    '...BBbbbbbbDD...',
    '..BBbbbbbbbbDD..',
    '..BbDbbbbbbDbD..',
    '..BbDrRrrrdDbD..',
    '..LsDbbbbbbDsS..',
    '...BbbbbDbbbD...',
  ]),
  upSwing: sword([
    '....BBbbbbbD....',
    '...BBbbbbbbDD...',
    '..BBbbbbbbbbDD..',
    '..BbDbbbbbbDbD..',
    '..LsDrRrrrdDbD..',
    '....BbbbbbbbbD..',
    '...BbbbbDbbDsS..',
  ]),
  side: sword([
    '.....BwbbbD.....',
    '.....BBbbbDD....',
    '....BBbBbbDD....',
    '....BbBbbDbD....',
    '....RrBbbDrd....',
    '....BbLsSbbD....',
    '....BbbbbbbDD...',
  ]),
  sideForward: sword([
    '.....BwbbbD.....',
    '.....BBbbbDD....',
    '....BBBbbbDD....',
    '...BBbbbDbbD....',
    '..LsbrrrDrrd....',
    '...sBbbbbbbD....',
    '....BbbbbbbDD...',
  ]),
  sideBack: sword([
    '.....BwbbbD.....',
    '.....BBbbbDD....',
    '....BBbbBbbD....',
    '....BbbDBbbDD...',
    '....RrrrDbbsS...',
    '....BbbbbDbS....',
    '....BbbbbbbDD...',
  ]),
};

const legs = {
  stand: sword(['....pPP..pPP....', '....kkK..kkK....']),
  stepLeft: sword(['....pPP..kkK....', '....kkK.........']),
  stepRight: sword(['....kkK..pPP....', '.........kkK....']),
  side: sword(['.....ppPP.......', '....kkkkK.......']),
  sideWide: sword(['....pp..PPP.....', '...kkk....KK....']),
  sideWideOther: sword(['....PP..ppp.....', '...KKk....kk....']),
  lunge: sword(['....pp...PPP....', '...kkk.....KK...']),
};

const scabbard = {
  down: sword(['gG...', '.uU..', '..uU.', '...uU', '....u']),
  side: sword(['gGu.....', '..UUuu..', '....UUuu', '......Gg']),
  up: sword(['....G', '...gu', '..uU.', '.uU..', 'u....']),
};

const swordsman = {
  down: [
    assemble([scabbard.down, 11, 17], [legs.stand, 0, 21], [swordBody.down, 0, 14], [swordHead.down, 0, 1]),
    assemble([scabbard.down, 11, 17], [legs.stepLeft, 0, 21], [swordBody.downSwing, 0, 14], [swordHead.down, 0, 2]),
    assemble([scabbard.down, 11, 17], [legs.stepRight, 0, 21], [swordBody.downSwing.flipX(), 0, 14], [swordHead.down, 0, 2]),
  ],
  up: [
    assemble([legs.stand, 0, 21], [swordBody.up, 0, 14], [scabbard.up, 1, 17], [swordHead.up, 0, 1]),
    assemble([legs.stepLeft, 0, 21], [swordBody.upSwing, 0, 14], [scabbard.up, 1, 17], [swordHead.up, 0, 2]),
    assemble([legs.stepRight, 0, 21], [swordBody.upSwing.flipX(), 0, 14], [scabbard.up, 1, 17], [swordHead.up, 0, 2]),
  ],
  side: [
    assemble([legs.side, 1, 21], [scabbard.side, 8, 17], [swordBody.side, 0, 14], [ribbon[0], 12, 9], [swordHead.side, 0, 1]),
    assemble([legs.sideWide, 1, 21], [scabbard.side, 8, 17], [swordBody.sideForward, 0, 14], [ribbon[1], 12, 10], [swordHead.side, 0, 2]),
    assemble([legs.sideWideOther, 1, 21], [scabbard.side, 8, 17], [swordBody.sideBack, 0, 14], [ribbon[2], 12, 10], [swordHead.side, 0, 2]),
  ],
};

const strike = {
  down: sword([
    '......Lsb',
    '....g.sSb',
    '.....GG..',
    '...xXgG..',
    '..xXXv.g.',
    '.xXXv....',
    'xXXv.....',
    'XXv......',
  ]),
  up: sword(['.x..', 'xXv.', 'xXv.', 'xXv.', 'xXv.', 'xXv.', 'xXv.', 'gGGg', '.uU.', '.Ls.', '.Bb.', '.BbD', '..bD']),
  side: sword(['......g...', 'xXXXXXGLsb', '.vvvvvgsSb', '......g...']),
};

const swordAttack = {
  down: assemble(
    [legs.stand, 0, 21],
    [swordBody.down, 0, 14],
    [swordHead.down, 0, 1],
    [strike.down, 1, 15],
  ),
  up: assemble([legs.stand, 0, 21], [swordBody.up, 0, 14], [swordHead.up, 0, 1], [strike.up, 11, 2]),
  side: assemble(
    [legs.lunge, 1, 21],
    [scabbard.side, 9, 17],
    [swordBody.sideForward, 2, 14],
    [ribbon[1], 12, 9],
    [swordHead.side, 1, 1],
    [strike.side, 0, 16],
  ),
};

const MAGE = {
  ...SKIN,
  h: 'ink2', H: 'ink3',
  Y: 'wood5', y: 'wood4', z: 'wood3', Z: 'wood2',
  P: 'plum3', p: 'plum2', q: 'plum1', Q: 'plum0',
  w: 'paper3', W: 'paper1',
  t: 'jade2', T: 'jade3', i: 'jade1',
  k: 'ink3', K: 'ink2',
  u: 'wood1', U: 'wood2',
  g: 'gold2', G: 'gold3', x: 'paper3', o: 'gold1',
};
const mage = (rows) => sprite(rows, MAGE);

const satgat = mage([
  '.......Yy.......',
  '......YYyz......',
  '.....YYyyyz.....',
  '....YYyzyyyz....',
  '...YYyyyzyyzz...',
  '..YYzyyyyyzyzz..',
  '.YYyyzyyyyyzyzz.',
  '.ZZZZZZZZZZZZZZ.',
]);
const mageFace = {
  down: mage(['..hSsssssssSSh..', '..hLLesssseSSh..', '..hLLesssseSSh..', '...LcsssssscS...', '....LssssSSS....']),
  up: mage(['..hhhhhhhhhhhh..', '..HHhhhhhhhhhh..', '..HHhhhhhhhhhh..', '...Hhhhhhhhhh...', '....hhhhhhhh....']),
  side: mage(['..SssSShhhhhhh..', '..LesssSHhhhhh..', '..LesssSHhhhhh..', '..scsssSShhhh...', '...sssSSShhh....']),
};
const robe = {
  down: mage([
    '....PwwwWWWq....',
    '...PPpwwWWqqQ...',
    '..PPpppwWppqQQ..',
    '..PpqppwWppQpQ..',
    '.PPpqtTtttiQpqQ.',
    '.wWWqpppppqQWWW.',
    '..LsPppppppqsS..',
    '...PpppqpppqQ...',
    '...kkK....kkK...',
  ]),
  downSwing: mage([
    '....PwwwWWWq....',
    '...PPpwwWWqqQ...',
    '..PPpppwWppqQQ..',
    '.PPpqppwWppQpQ..',
    '.wWWqtTtttiQpqQ.',
    '..LsqpppppqQpqQ.',
    '...PPppppppqWWW.',
    '...PppppqppqQsS.',
    '...kkK..........',
  ]),
  up: mage([
    '....PPppppqq....',
    '...PPppppppqQ...',
    '..PPppppppppQQ..',
    '..PpqppppppQpQ..',
    '.PPpqtTtttiQpqQ.',
    '.wWWqppppppQWWW.',
    '..LsPppppppqsS..',
    '...PpppqpppqQ...',
    '...kkK....kkK...',
  ]),
  upSwing: mage([
    '....PPppppqq....',
    '...PPppppppqQ...',
    '..PPppppppppQQ..',
    '.PPpqppppppQpQ..',
    '.wWWqtTtttiQpqQ.',
    '..LsqppppppQpqQ.',
    '...PPppppppqWWW.',
    '...PppppqppqQsS.',
    '...kkK..........',
  ]),
  side: mage([
    '.....PwpppqQ....',
    '....PPppppqQ....',
    '....PpPPppqqQ...',
    '...PPPPpppqqQ...',
    '...tTPppppqiQ...',
    '...PwWWpppqqQ...',
    '...PpLsppppqqQ..',
    '...PpppppppqqQ..',
    '....kkkK........',
  ]),
  sideForward: mage([
    '.....PwpppqQ....',
    '....PPppppqQ....',
    '...PPPPpppqqQ...',
    '..PPPppppqqqQ...',
    '..wWWTttttqiQ...',
    '..LsPpppppqqQ...',
    '...PpppppppqqQ..',
    '..PppppppppqqQ..',
    '..kkk....KKK....',
  ]),
  sideBack: mage([
    '.....PwpppqQ....',
    '....PPppppqQ....',
    '....PpppPPqqQ...',
    '...PppppPPPqQ...',
    '...tTtttiPPqQ...',
    '...PppppqwWWQ...',
    '...PpppppqLsqQ..',
    '..PppppppppqqQ..',
    '..KKk....kkk....',
  ]),
};

const staff = mage(['.gG.', 'gGxG', 'ogGg', '.og.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', '.Uu.']);

const mageFrames = {
  down: [
    assemble([robe.down, 0, 14], [mageFace.down, 0, 9], [satgat, 0, 1], [staff, 11, 9]),
    assemble([robe.downSwing, 0, 14], [mageFace.down, 0, 10], [satgat, 0, 2], [staff, 11, 8]),
    assemble([robe.downSwing.flipX(), 0, 14], [mageFace.down, 0, 10], [satgat, 0, 2], [staff, 11, 9]),
  ],
  up: [
    assemble([staff, 0, 9], [robe.up, 0, 14], [mageFace.up, 0, 9], [satgat, 0, 1]),
    assemble([staff, 0, 8], [robe.upSwing, 0, 14], [mageFace.up, 0, 10], [satgat, 0, 2]),
    assemble([staff, 0, 9], [robe.upSwing.flipX(), 0, 14], [mageFace.up, 0, 10], [satgat, 0, 2]),
  ],
  side: [
    assemble([robe.side, 0, 14], [mageFace.side, 0, 9], [staff, 11, 9], [satgat, 0, 1]),
    assemble([robe.sideForward, 0, 14], [mageFace.side, 0, 10], [staff, 11, 9], [satgat, 0, 2]),
    assemble([robe.sideBack, 0, 14], [mageFace.side, 0, 10], [staff, 11, 10], [satgat, 0, 2]),
  ],
};

const cast = {
  down: mage([
    '....GG....',
    '...GxxG...',
    'ws.Gxxg.sw',
    'WLsgGgosLW',
    '..s.oo.s..',
    '....Uu....',
    '....Uu....',
    '....Uu....',
  ]),
  up: mage(['.GG.', 'GxxG', 'Gxxg', 'ogGo', '.oo.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', '.Uu.', 'LsuW', '.sWW', '.UWp', '.Uup', '..uq']),
  side: mage(['.GG......', 'GxxGoUu..', 'GxxgoUULW', 'ogGo..sSW']),
};

const mageAttack = {
  down: assemble([robe.down, 0, 14], [mageFace.down, 0, 9], [satgat, 0, 1], [cast.down, 3, 14]),
  up: assemble([robe.up, 0, 14], [mageFace.up, 0, 9], [satgat, 0, 1], [cast.up, 11, 1]),
  side: assemble([robe.sideForward, 1, 14], [mageFace.side, 1, 9], [satgat, 0, 1], [cast.side, 0, 15]),
};

export const players = {
  swordsman: { ...swordsman, attack: swordAttack },
  mage: { ...mageFrames, attack: mageAttack },
};

/** 쓰러진 자리에 떠오르는 혼불. 직업에 상관없이 같은 그림을 쓴다. */
export const deadPlayer = new Canvas(WIDTH, HEIGHT).ellipse(7.5, 21.5, 5, 1.6, 'shadow').blit(
  sprite(
    [
      '................',
      '........W.......',
      '.......WW.......',
      '......wW........',
      '......wWW.......',
      '.....wwWWW......',
      '....xwwWWWB.....',
      '...xxxwwWWWB....',
      '..xxxxxwwWWBB...',
      '..xxxxxxwwWWB...',
      '.xxxxxxxxwWWBB..',
      '.xxxxxxxxwwWWB..',
      '.xeexxxxeewWWB..',
      '.xxxxxxxxxwWWB..',
      '.xcxxxxxxcwWWB..',
      '.wxxxeexxwwWBB..',
      '..wwxxxxwwWWB...',
      '..WwwwwwwWWBB...',
      '...WWWWWWBBB....',
      '................',
    ],
    { x: 'paper3', w: 'blue5', W: 'blue4', B: 'blue3', e: 'ink3', c: 'rose' },
  ).outline('blue1'),
);
