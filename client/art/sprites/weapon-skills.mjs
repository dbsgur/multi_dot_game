import { Canvas, sprite } from '../lib/canvas.mjs';

/** 스킬 아이콘 72개. 바탕색은 무기마다 하나씩이고, 안쪽 14×14에 기술의 모양을 그린다. 이동 스킬도 같은 바탕을 쓴다. */
export const INNER = 14;

const INK = {
  x: 'paper3', w: 'blue5', m: 'blue4', n: 'blue3', N: 'blue2', U: 'blue1', u: 'blue0',
  y: 'gold3', g: 'gold2', o: 'gold1',
  R: 'red3', r: 'red2', d: 'red1', D: 'red0', t: 'rose',
  p: 'plum3', P: 'plum2', q: 'plum1', Q: 'plum0',
  j: 'jade3', J: 'jade2', i: 'jade1',
  L: 'leaf5', l: 'leaf4', v: 'leaf2',
  W: 'wood5', K: 'wood4', h: 'wood3', H: 'wood2', k: 'wood1',
  z: 'skin3', s: 'skin2', S: 'skin1',
  A: 'paper1', a: 'stone3', b: 'stone2', c: 'stone1', e: 'ink3', E: 'ink2', I: 'ink',
};
export const PLATES = {
  glaive: ['red2', 'red1', 'red0'],
  katana: ['blue2', 'blue1', 'blue0'],
  twin: ['gold2', 'gold1', 'wood2'],
  great: ['stone2', 'stone1', 'ink3'],
  guard: ['leaf4', 'leaf3', 'leaf2'],
  staff: ['plum2', 'plum1', 'plum0'],
  bow: ['jade2', 'jade1', 'leaf0'],
  orb: ['ink3', 'ink2', 'ink'],
  beads: ['wood3', 'wood2', 'wood1'],
};

export function plate([light, face, dark], drawing) {
  const canvas = new Canvas(16, 16, 'ink').rect(1, 1, 14, 14, face).rect(1, 1, 14, 1, light).rect(1, 1, 1, 13, light);
  canvas.rect(2, 14, 13, 1, dark).rect(14, 2, 1, 13, dark);
  for (const [x, y] of [[0, 0], [15, 0], [0, 15], [15, 15]]) canvas.set(x, y, 0);
  return canvas.blit(drawing, 1, 1);
}

export const draw = (rows) => sprite(rows, INK);
/** 바탕과 떨어져 보이게 먹 외곽선을 두른 그림. */
export const solid = (rows) => draw(rows).outline('ink');
export const empty = () => new Canvas(INNER, INNER);
export const layered = (...parts) => parts.reduce((canvas, [part, x = 0, y = 0]) => canvas.blit(part, x, y), empty());

/**
 * 휘두른 자국. 각도는 도 단위이고 오른쪽이 0, 아래가 90이다. from 쪽이 가늘고 to 쪽이 두껍다.
 * colors는 바깥 가장자리부터.
 */
export function swing(cx, cy, radius, from, to, width, colors) {
  const canvas = empty();
  const span = to - from;
  for (let y = 0; y < INNER; y++) {
    for (let x = 0; x < INNER; x++) {
      const [dx, dy] = [x - cx, y - cy];
      const depth = radius - Math.hypot(dx, dy);
      const angle = ((((Math.atan2(dy, dx) * 180) / Math.PI - Math.min(from, to)) % 360) + 360) % 360;
      if (angle > Math.abs(span)) continue;
      const progress = span > 0 ? angle / span : 1 + angle / span;
      const thick = width * Math.min(1, progress * 1.6) ** 0.8 * Math.min(1, (1 - progress) * 8 + 0.25);
      if (depth < 0 || depth > thick) continue;
      canvas.set(x, y, colors[Math.min(colors.length - 1, Math.floor((depth / width) * colors.length))]);
    }
  }
  return canvas;
}
const WHITE = ['paper3', 'blue5', 'blue4'];
const STAR = draw(['...y...', '...x...', '.y.x.y.', 'yxxxxxy', '.y.x.y.', '...x...', '...y...']);
const SPARK = draw(['.y.', 'yxy', '.y.']);
const UP = solid(['...yy...', '..yggy..', '.yggggy.', 'yggggggo', '..yggo..', '..yggo..', '..yggo..', '..oooo..']);
const DOWN = solid(['..pppp..', '..pPPq..', '..pPPq..', '..pPPq..', 'pPPPPPPq', '.pPPPPq.', '..pPPq..', '...qq...']);

const glaive = {
  glaive_sweep: layered(
    [swing(6.5, 11, 10.6, 185, 355, 4, WHITE)],
    [swing(6.5, 12, 5.6, 200, 340, 1.8, ['gold2'])],
    [draw(['y']), 6, 11],
  ),
  glaive_thrust: solid([
    '..............',
    'y.............',
    '.yy...........',
    '...yy..m......',
    '.......mxx....',
    '.........wxx..',
    'hhhhhhhrgwwwx.',
    'kkkkkkkrgmmmx.',
    '.........mxx..',
    '.......nxx....',
    '...yy..n......',
    '.yy...........',
    'y.............',
    '..............',
  ]),
  glaive_whirl: layered(
    [swing(6.5, 6.5, 7, 180, 290, 3.6, WHITE)],
    [swing(6.5, 6.5, 7, 300, 410, 3.6, WHITE)],
    [swing(6.5, 6.5, 7, 60, 170, 3.6, WHITE)],
    [SPARK, 5, 5],
  ),
  glaive_charge: layered(
    [draw(['yyy..', '.....', 'y.yyy', '.....', '.....', '.....', 'y.yyy', '.....', 'yyy..']), 0, 2],
    [solid(['....mxx....', '.....mwwxx.', 'hhhhrgwwwwx', 'kkkkrgmmwx.', '.....nxx...']), 1, 4],
    [draw(['y..', '.y.', '...', '.y.', 'y..']).flipX(), 11, 0],
    [draw(['y..', '.y.', '...', '.y.', 'y..']).flipX(), 11, 9],
  ),
  glaive_dragon: draw([
    '..............',
    'jxxxxxxxxxxj..',
    '.JjjjjjjjjjJ.y',
    '..xxxxxxxxx...',
    'y..JjjjjjJ....',
    '....xxxxxxx...',
    '.....JjjjjJ...',
    '....xxxxxx..y.',
    '...JjjjJ......',
    '....xxxxx.....',
    '.y...JjjJ.....',
    '......xxx.....',
    '.....Jj.......',
    '......x.......',
  ]),
  glaive_ankle: layered(
    [solid(['kkkkk....', 'khHHk....', 'khHHk....', 'khHHk....', 'khHHkk...', 'khHHHHkk.', 'khHHHHHHk', 'eeeeeeeee']), 3, 1],
    [draw(['xx............', '.xxxx.........', '...xwwxxx.....', '.....wwwwxxxx.', '........mmwwxx']), 0, 8],
  ),
  glaive_spirit: layered(
    [draw([
      '......y.......',
      '..y...yy......',
      '......ygy..y..',
      '...y.yggy.....',
      '...yyygooy.y..',
      '..yggggoogyy..',
      '..yggooooggy..',
      '.yggoorrooggy.',
      '.yggorrrroggy.',
      '.yggorddroggy.',
      '.yggorddroggy.',
      '..yggorroggy..',
      '...yyggggyy...',
      '.....yyyy.....',
    ])],
    [draw(['..xx..', '.xxxx.', 'xx..xx', '......', '..xx..', '.xxxx.', 'xx..xx']), 4, 5],
  ),
  glaive_moon: layered(
    [solid([
      '....yyyy......',
      '...yygg.......',
      '..yygg........',
      '..yyg.........',
      '.yyyg.........',
      '.yyyg.........',
      '.yyyg.........',
      '..yygg....g...',
      '..yyyggggg....',
      '...yyyygg.....',
      '....yyyy......',
    ]), 1, 1],
    [draw(['....xxxxxxxxxx', 'xxxxwwwwwwxxx.', '....mmmmm.....']), 0, 5],
  ),
};

const katana = {
  katana_draw: layered(
    [solid([
      '............x.',
      '...........xm.',
      '..........xm..',
      '.........xm...',
      '........xm....',
      '......gxm.....',
      '.......gg.....',
      '.....rr.......',
      '....rRr.......',
      '...rRr........',
      '..rRr.........',
      '.rRr..........',
      '.grr..........',
      '..............',
    ])],
    [SPARK, 4, 1],
    [draw(['y....', '.y...', '..y..']), 8, 8],
  ),
  katana_flurry: layered(
    [draw(['......xxx', '....xxwm.', '..xxwm...', '.xwm.....', 'xm.......']), 0, 0],
    [draw(['......xxx', '....xxwm.', '..xxwm...', '.xwm.....', 'xm.......']), 3, 4],
    [draw(['......xxx', '....xxwm.', '..xxwm...', '.xwm.....', 'xm.......']), 5, 9],
  ),
  katana_step: layered(
    [draw(['.uu.', 'uuuu', '.uu.', 'uuuu', 'uuuu', 'uuuu', 'u..u']), 0, 5],
    [draw(['.NN.', 'NNNN', '.NN.', 'NNNN', 'NNNN', 'NNNN', 'N..N']), 4, 4],
    [solid(['..EEE...', '.EEEEE..', '.xxxxx..', '.szsz...', '.UUUU.x.', 'UUUUUxm.', '.UUUxm..', '.AAAA...', '.A..A...']), 6, 2],
  ),
  katana_wound: layered(
    [draw(['..........xxx.', '........xxwm..', '......xxwm....', '....xxwm......', '..xxwm........', '.xwm..........', 'xm............']), 0, 0],
    [solid(['..r..', '..r..', '.rRr.', 'rRrrd', 'rrrdd', '.ddd.']), 7, 7],
    [solid(['.r.', 'rRd', '.d.']), 2, 8],
  ),
  katana_flash: layered(
    [draw(['....mmmmmm....', 'xxxxxxxxxxxxxx', '....wwwwww....']), 0, 6],
    [draw(['...x...', '...x...', '..xxx..', 'xxxxxxx', '..xxx..', '...x...', '...x...']), 7, 1],
    [draw(['x', 'x']), 10, 0],
    [draw(['nn......', '..nnnnnn']), 0, 11],
  ),
  katana_read: solid([
    '..............',
    '..............',
    '....xxxxxx....',
    '..xxwwwwwwxx..',
    '.xwwwgggwwwwx.',
    'xwwwgoIogwwwwx',
    'xwwwgIIIgwwwwx',
    'xwwwgoIogwwwwx',
    '.xwwwgggwwwwx.',
    '..xxwwwwwwxx..',
    '....xxxxxx....',
    '..............',
    '..............',
    '..............',
  ]),
  katana_petals: layered(
    [swing(6.5, 6.5, 7, 100, 330, 2, WHITE)],
    [solid(['.tx', 'ttt', 'Rt.']), 8, 1],
    [solid(['tx.', 'ttt', '.Rt']), 1, 7],
    [solid(['.tt.', 'txtt', 'tttR', '.RR.']), 5, 5],
    [solid(['xt.', 'ttR']), 9, 9],
    [solid(['tx', 'Rt']), 2, 2],
  ),
  katana_void: layered(
    [swing(6.5, 6.5, 6.8, -60, 270, 2.6, ['paper3', 'paper3', 'blue5'])],
    [draw(['y']), 6, 6],
  ),
};

const twin = {
  twin_strike: layered(
    [solid(['......xx', '.....xwm', '....xwm.', '...xwm..', 'r.xwm...', '.gwm....', '.kg.....', 'k..g....']), 0, 0],
    [solid(['......xx', '.....xwm', '....xwm.', '...xwm..', 'r.xwm...', '.gwm....', '.kg.....', 'k..g....']), 5, 5],
  ),
  twin_dance: layered(
    [swing(6.5, 6.5, 7, 180, 345, 4.4, WHITE)],
    [swing(6.5, 6.5, 7, 0, 165, 4.4, ['red3', 'red2', 'red1'])],
    [solid(['xg', 'gx']), 6, 6],
  ),
  twin_gale: layered(
    [draw([
      '....xxxxx.....',
      '..xxx...xxx...',
      '.........xx...',
      '.xxxxxxxxx....',
      '..............',
      'xxxxxxxxxxxx..',
      '...........xx.',
      '........x..xx.',
      '........xxxx..',
      '..xxxxx.......',
      '......xx......',
      '...xxxx.......',
    ]).outline('red1'), 0, 1],
    [solid(['....xx', '..xxm.', '.xxm..', 'gxm...', 'kg....']), 8, 8],
    [solid(['...x', '.xxm', 'gxm.', 'kg..']), 0, 0],
  ),
  twin_drain: layered(
    [solid(['.rr...rr.', 'rRRr.rrrd', 'rRrrrrrrd', 'rrrrrrrrd', '.rrrrrrd.', '..rrrrd..', '...rrd...', '....d....']), 2, 5],
    [solid(['.......xx', '......xwm', '.....xwm.', '....xwm..', '.g.xwm...', '..gwm....', '..kg.....', '.k..g....']), 4, 0],
  ),
  twin_storm: layered(
    [draw([
      'x.....x.....x.',
      '.x....x....x..',
      '.wx...x...xw..',
      '..wx..x..xw...',
      '...wx.w.xw....',
      '....wwywxw....',
      'xxxxwyyywxxxxx',
      '....wwywww....',
      '...xw.w.wx....',
      '..xw..x..wx...',
      '.xw...x...wx..',
      '.x....x....x..',
      'x.....x.....x.',
      '..............',
    ]).outline('red1')],
  ),
  twin_rhythm: layered(
    [solid([
      '...rrrrrr...',
      '.rrAAAAAArr.',
      'rAAxxxxxxAAr',
      'rAxxrrrUxxAr',
      'dAxxrrUUxxAd',
      'dAxxrUUUxxAd',
      'rdAxxxxxxAdr',
      'rrddAAAAddrr',
      '.irriirriir.',
      '..irriirri..',
    ]), 1, 4],
    [solid(['W......', '.HH....', '...HH..', '.....HW']), 0, 0],
    [solid(['W.H..', '..H..', '.WW..']), 9, 0],
  ),
  twin_cross: layered(
    [draw(['xx..........xx', 'xwx........xwx', '.xwx......xwx.', '..xwx....xwx..', '...xwx..xwx...', '....xwxxwx....', '.....xwwx.....', '.....xwwx.....', '....xwxxwx....', '...xwx..xwx...', '..xwx....xwx..', '.xwx......xwx.', 'xwx........xwx', 'xx..........xx']).outline('red1')],
    [solid(['.r.', 'rRd', '.d.']), 6, 10],
  ),
  twin_finale: layered(
    [solid(['.xx', 'xwm', 'xwm', 'xwm', '.wm', '.m.']), 5, 0],
    [solid(['.xx', 'xwm', 'xwm', 'xwm', '.wm', '.m.']).flipY(), 5, 8],
    [solid(['.xxxx.', 'xwwwwm', '.mmmm.']), 0, 5],
    [solid(['.xxxx.', 'xwwwwm', '.mmmm.']), 8, 5],
    [solid(['tt..', 'tRr.', '.rrr', '..r.']), 1, 1],
    [solid(['tt..', 'tRr.', '.rrr', '..r.']).flipX(), 9, 1],
    [solid(['tt..', 'tRr.', '.rrr', '..r.']).flipY(), 1, 9],
    [solid(['tt..', 'tRr.', '.rrr', '..r.']).flipX().flipY(), 9, 9],
    [solid(['yg', 'go']), 6, 6],
  ),
};

const TOWER = solid(['.aaaaaaa.', 'arrrrrrdb', 'argrrrgdb', 'arxgrgxdb', 'arrrgrrdb', 'arxgggxdb', 'arxxxxxdb', 'addddddDb', '.bbbbbbb.']);
const great = {
  great_bash: layered([TOWER, 0, 3], [STAR, 7, 0], [draw(['y', '.', 'y']), 12, 9]),
  great_taunt: solid([
    'gg..........gg',
    '.ggg......ggg.',
    '..gRrrrrrrRg..',
    '..rrrrrrrrrr..',
    '.rgggrrrrgggd.',
    '.rrxggrrggxrd.',
    '.rrxIxrrxIxrd.',
    '.rrrrrggrrrrd.',
    '.rrrrggggrrdd.',
    '.rIIIIIIIIIId.',
    '.rIxxIxxIxxId.',
    '..rIIIIIIIId..',
    '..rxIIIIIIxd..',
    '...dddddddd...',
  ]),
  great_wall: layered(
    [solid([
      'aaaaIaaaaaIaaa',
      'abbbIabbbbIabb',
      'bbbcIbbbbcIbbb',
      'IIIIIIIIIIIIII',
      'aaIaaaaaIaaaaa',
      'bbIabbbbIabbbb',
      'bcIbbbbcIbbbbc',
      'IIIIIIIIIIIIII',
      'aaaaIaaaaaIaaa',
      'abbbIabbbbIabb',
      'bbbcIbbbbcIbbb',
    ]), 0, 3],
    [UP, 3, 1],
  ),
  great_quake: layered(
    [solid(['.aaaa..', 'abbbbc.', 'abcbcbc', 'abbbbbc', '.gggo..', '.gggo..']).flipY(), 3, 0],
    [draw([
      '......yy......',
      'R....yyyy....R',
      '.II.yxxxxy.II.',
      '..rIIyxxyIIr..',
      '.r..IrIIrI..r.',
      'I..Ir.I..rI..I',
      '..I..rI...I...',
      '.I....I....II.',
    ]), 0, 6],
  ),
  great_ward: layered(
    [draw([
      '....yyyyyy....',
      '..yyggggggyy..',
      '.yg........gy.',
      '.y..x.......y.',
      'yg.x........gy',
      'y.x..........y',
      'y............y',
      'y............y',
      'y............y',
      'y............y',
      'y............y',
      'yyyyyyyyyyyyyy',
    ]), 0, 1],
    [solid(['.zz.', '.zz.', 'jJJi', 'jJJi', 'jJJi']), 5, 6],
    [solid(['zz.', 'zz.', 'nNN', 'nNN']), 2, 7],
    [solid(['.zz', '.zz', 'rrd', 'rrd']), 9, 7],
  ),
  great_fist: layered(
    [draw(['y.....y....y..', '.y....y...y...', '..............', '..............', 'yy..........yy', '..............', '..............', '..............', 'yy..........yy']), 0, 0],
    [solid(['.aaaaaaa..', 'aabaabaabc', 'abcabcabcc', 'bbbbbbbbbc', 'abbbbbbbcc', 'bbccccbbce', '.bbbbbbce.', '..gyygggo.', '..ggggggo.']), 2, 3],
  ),
  great_counter: layered(
    [solid(['.aaaaaa.', 'arrrrrdb', 'argrrgdb', 'arrggrdb', 'arrggrdb', 'arxrrxdb', 'arxxxxdb', 'addddddb', '.bbbbbb.']), 0, 4],
    [solid(['.....yyyy..', '...yyggggy.', '..yg....ggy', '.........gy', '..........y', '...y.....gy', '..yg....gg.', '.yggggggg..', '..yg.......', '...y.......']), 3, 1],
  ),
  great_unbroken: layered(
    [draw(['y......y.....y', '.y.....y....y.', '..............', '..............', '..............', 'yy..........yy', '..............', '..............', '..............', '.y..........y.', 'y............y']), 0, 0],
    [solid(['.gyyyyyyg.', 'gyggggggoo', 'gygrggrgoo', 'gyrRrrrdoo', 'gyrrrrrdoo', 'gygrrrdgoo', 'gyggrdggoo', '.gyggggoo.', '..gygooo..', '...ooo....']), 2, 2],
  ),
};

const ROUND = solid(['..KWWK..', '.KrrrrH.', 'KrRyyrdH', 'WrygyrdH', 'WryggrdH', 'KrrrrddH', '.HddddH.', '..HHHH..']);
const guard = {
  guard_slash: layered(
    [swing(12, 3, 11, 95, 185, 3.4, WHITE)],
    [solid(['.xx......', 'xwx......', 'mwwx.....', '.mwwx.g..', '..mwwg...', '...mgkk..', '...g.kkk.', '......kkg'])  , 4, 3],
  ),
  guard_bash: layered([ROUND, 0, 4], [STAR, 7, 0], [draw(['y', '.', 'y']), 11, 10]),
  guard_taunt: layered(
    [solid(['........gg', '......ggyo', '...hhhgyyo', 'hhhKKKgyyo', 'kkkhhhgyyo', '...kkkggyo', '......oogo', '........oo']), 0, 3],
    [draw(['x..', '.x.', '..x', '...', 'xxx', '...', '..x', '.x.', 'x..']), 11, 2],
  ),
  guard_charge: layered(
    [draw(['xxxx.....', '.........', 'xx.xxxx..', '.........', 'xxxxxx...', '.........', 'xx.xxx...']), 0, 4],
    [ROUND, 5, 3],
    [draw(['y', 'y', '.', 'y', 'y']), 13, 5],
  ),
  guard_resolve: layered(
    [solid(['.x.', 'xwm', 'xwm', 'xwm', 'xwm', 'xwm', 'xwm', 'ggg', '.k.', '.k.', '.g.']), 5, 1],
    [solid(['g.....g', 'ggggggo']), 3, 8],
    [draw(['..y..', '.yyy.', 'yy.yy', '..y..', '.yyy.', 'yy.yy']), 0, 1],
    [draw(['..y..', '.yyy.', 'yy.yy', '..y..', '.yyy.', 'yy.yy']), 9, 1],
  ),
  guard_stabs: layered(
    [solid(['kgxxxxxxw.', 'kgmmmmmmmw']), 0, 1],
    [solid(['kgxxxxxxw.', 'kgmmmmmmmw']), 4, 6],
    [solid(['kgxxxxxxw.', 'kgmmmmmmmw']), 1, 11],
    [draw(['yy.y']), 0, 6],
    [draw(['y.y']), 11, 1],
  ),
  guard_riposte: layered(
    [solid(['x.........x', 'xx.......xx', '.wx.....xw.', '..wx...xw..', '...wx.xw...', '....wxw....', '....xwx....', 'g..xw.wx..g', '.gxw...wxg.', '.kg.....gk.', 'k.g.....g.k']), 1, 3],
    [STAR, 3, 2],
  ),
  guard_crush: layered(
    [solid(['.aaaaaa', 'arrrrr.', 'arrrr..', 'arrrrr.', 'arrrr..', 'arrr...', '.arrr..', '..arr..', '...a...']), 0, 5],
    [solid(['aaaaa.', '.rrrdb', 'rrrrdb', '.rrrdb', 'rrrrdb', '.rrdb.', 'rrdb..', 'rdb...', '.b....']), 8, 5],
    [solid(['xwm', 'xwm', 'xwm', 'xwm', 'xwm', 'xwm', '.x.']), 5, 0],
    [draw(['y...........y.', '..............', '.y.........y..']), 0, 1],
  ),
};

const FLAME_ROWS = ['...y....', '..yy..y.', '..ygy.y.', '.yggyyy.', '.yggggyy', 'yggooggy', 'ygorroog', 'ygrrrrog', '.orrrro.'];
const staff = {
  staff_fireball: draw([
    '..............',
    '.........r.r..',
    '.....r..rr.r..',
    '...r.rrrRr....',
    '...rrRRRRrr...',
    '..rrRRooRRr...',
    '..rRRooooor...',
    '.rrRoogyyor...',
    '.rRRogyxxor...',
    '.rRRogyxxor...',
    '.rrRRoggoRr...',
    '..rrRRRRRr....',
    '...rrrrrr.....',
    '..............',
  ]),
  staff_icebolt: layered(
    [solid(['.......xxxx', '.....xxwwmx', '....xwwwmmx', '...xwwmmnx.', '..xwwmmnn..', '.xxwmmnn...', 'xwxmmnn....', '.xmnnn.....', '..xn.......', '.x.........']), 2, 1],
    [draw(['....m', '...m.', '..m..', '.m...', 'm....']), 0, 8],
    [draw(['.x.', 'xmx', '.x.']), 1, 2],
    [draw(['.x.', 'xmx', '.x.']), 10, 9],
  ),
  staff_thunder: solid([
    '......yyyy....',
    '.....yyyg.....',
    '....yyyg......',
    '....yyg.......',
    '...yyyyyyy....',
    '...ggyyyg.....',
    '....yyyg......',
    '....yyg.......',
    '...yyyyy......',
    '...gyyg.......',
    '...yyg........',
    '..yyg.........',
    '..yg..........',
    '.y............',
  ]),
  staff_frost_field: draw([
    '......xx......',
    '....x.xx.x....',
    '..x..xxxx..x..',
    '..xx..xx..xx..',
    '...xx.xx.xx...',
    '.x..xxmmxx..x.',
    'xxxxxmnnmxxxxx',
    'xxxxxmnnmxxxxx',
    '.x..xxmmxx..x.',
    '...xx.xx.xx...',
    '..xx..xx..xx..',
    '..x..xxxx..x..',
    '....x.xx.x....',
    '......xx......',
  ]),
  staff_meteor: layered(
    [draw([
      '...........gyy',
      '.........ggyyy',
      '........ogyyg.',
      '......roogyyg.',
      '.....rroogyg..',
      '....rrRoogg...',
      '...rrRRooo....',
      '...rRRRRor....',
      '..rrRRRRr.....',
      '..rrRRRrr.....',
      '..rrrrrr......',
    ])],
    [solid(['.aab..', 'aabbc.', 'abcbcc', 'bbbbce', '.bcce.']), 1, 7],
    [draw(['r.', '.r']), 9, 9],
    [draw(['g']), 11, 12],
  ),
  staff_stone: layered(
    [solid(['...aa...', '..aabc..', '..aabc..', '..abbc..', '.aabbcc.', '.aabcbc.', '.abbbcc.', '.aabbcc.', 'aabbcbcc', 'abbbbbce']), 3, 1],
    [solid(['.ab.', 'abbc', 'bbcc']), 0, 9],
    [solid(['.ab.', 'abbc', 'bbcc']), 10, 9],
    [draw(['h.hh.hhh.hh.hh']), 0, 13],
  ),
  staff_sea_of_fire: layered(
    [draw(FLAME_ROWS), 3, 0],
    [draw(FLAME_ROWS), -2, 4],
    [draw(FLAME_ROWS), 8, 4],
    [draw(['orrrrorrrrorrr', 'rrddrrrddrrrdd']), 0, 12],
  ),
  staff_storm: layered(
    [solid(['....yy..', '..yyg...', '.yyyyy..', '...yg...', '..yg....', '..y.....']), 0, 7],
    [solid(['....yy..', '..yyg...', '.yyyyy..', '...yg...', '..yg....', '..y.....']), 6, 7],
    [solid(['....aaaa....', '..aaaabbbaa.', '.aabbbbbbbbc', 'aabbbbbbbbbc', 'bbbccccccccc', '.cccccccccc.']), 1, 1],
  ),
};

const ARROW = solid(['.........xxx', '..........xx', '........h..x', '.......h....', '......h.....', '.....h......', '....h.......', '...h........', 'r.h.........', 'rr..........', 'rrr.........']);
const bow = {
  bow_aimed: layered(
    [draw(['.....xxxx.....', '...xx....xx...', '..x........x..', '.x..........x.', '.x..........x.', 'x............x', 'x............x', 'x............x', 'x............x', '.x..........x.', '.x..........x.', '..x........x..', '...xx....xx...', '.....xxxx.....'])],
    [solid(['..rr..', '.rxxr.', 'rxrrxr', 'rxrrxr', '.rxxr.', '..rr..']), 4, 4],
    [draw(['x', 'x', 'x']), 6, 0],
    [draw(['x', 'x', 'x']), 7, 11],
    [draw(['xxx']), 0, 7],
    [draw(['xxx']), 11, 6],
  ),
  bow_rapid: layered(
    [solid(['r.......m.', 'rrhhhhhhxx', 'r.......m.']), 0, 1],
    [solid(['r.......m.', 'rrhhhhhhxx', 'r.......m.']), 4, 5],
    [solid(['r.......m.', 'rrhhhhhhxx', 'r.......m.']), 1, 9],
  ),
  bow_barrage: layered(
    [solid(['..rr..', '.rxxr.', 'rxrrxr', 'rxrrxr', '.rxxr.', '..rr..']), 7, 4],
    [solid(['r.....m.', 'rrhhhhxx', 'r.....m.']), 0, 0],
    [solid(['r.....m.', 'rrhhhhxx', 'r.....m.']), 0, 10],
    [solid(['r....m.', 'rrhhhxx', 'r....m.']), 0, 5],
    [draw(['y.', '.y']), 9, 1],
    [draw(['.y', 'y.']), 9, 11],
  ),
  bow_pin: layered(
    [solid(['r.r.r', 'rrrrr', '.rhr.', '..h..', '..h..', '..h..', '..h..', '..m..']), 4, 0],
    [solid(['.LlLlLlLl.', 'L..v..v..l', 'l.LlLlLl.v', '.v......v.', '..lvlvlv..']), 2, 8],
  ),
  bow_rain: layered(
    [solid(['r.r', '.h.', '.h.', '.h.', 'xxx', '.m.']), 0, 0],
    [solid(['r.r', '.h.', '.h.', '.h.', 'xxx', '.m.']), 5, 3],
    [solid(['r.r', '.h.', '.h.', '.h.', 'xxx', '.m.']), 10, 1],
    [solid(['r.r', '.h.', '.h.', '.h.', 'xxx', '.m.']), 1, 8],
    [solid(['r.r', '.h.', '.h.', '.h.', 'xxx', '.m.']), 9, 8],
  ),
  bow_poison: layered(
    [ARROW, 1, 1],
    [solid(['..p..', '..p..', '.pxP.', 'pxPPq', 'pPPPq', '.qqq.']), 0, 0],
    [solid(['.p.', 'pPq', '.q.']), 9, 8],
  ),
  bow_hawkeye: solid([
    '..............',
    '....hhhhhh....',
    '..hhKKKKhhh...',
    '.hKKxxxxKKhh..',
    '.hxxxxxxxxKhh.',
    'hxxkkkkkxxxKh.',
    'hxxyyyIykxxKhh',
    'ggxyyIIykxxKhh',
    'gygxyyyyxxKKhh',
    'oggxxxxxxxKhhk',
    '.oo.xxxxxKKhhk',
    '.o...xxxKKhhkk',
    '......KKhhkkk.',
    '..............',
  ]),
  bow_heaven: layered(
    [draw(['y....y....', '.y...y...y', '..........', '..........', '..........', 'yy........', '..........', '..........', '..........', '.y...y...y', 'y....y....']), 0, 1],
    [solid(['.ggg...', '.x.yg..', 'x...yg.', 'x....yg', 'x....yg', 'x....yg', 'x....yg', 'x....yg', 'x....yg', 'x...yg.', '.x.yg..', '.ggg...']), 3, 1],
    [solid(['........y..', 'rrWWWWWWyx.', 'rrhhhhhhyxx', '........y..']), 1, 5],
  ),
};

const orb = {
  orb_inspire: layered(
    [draw(['..ooooooo..', '.oo.....oo.', 'oo.......oo', 'o.........o', 'o.........o', 'o.........o', 'oo.......oo', '.oo.....oo.', '..ooooooo..']), 1, 4],
    [UP, 3, 2],
    [draw(['y']), 1, 1],
    [draw(['y']), 12, 2],
  ),
  orb_weaken: layered(
    [solid(['.........xx', '........xwm', '.......xwm.', '......xwm..', '...........', '...xwm.....', 'g.xwm......', '.gwm.......', '.kg........', 'k..g.......']), 0, 0],
    [DOWN, 6, 6],
  ),
  orb_barrier: layered(
    [draw([
      '....jjjjjj....',
      '..jjJJJJJJjj..',
      '.jJ........Jj.',
      '.jJ.xx.....Jj.',
      'jJ.xx.......Jj',
      'jJ.x........Jj',
      'jJ..........Jj',
      'jJ..........Jj',
      'jJ..........Jj',
      'jJ.........xJj',
      '.jJ.......xxj.',
      '.jJ......xxJj.',
      '..jjJJJJJJjj..',
      '....jjjjjj....',
    ])],
    [solid(['.pp.', 'pxPq', 'pPPq', '.qq.']), 5, 5],
  ),
  orb_rift: draw([
    '.p..........p.',
    '..pp...rp.p...',
    '.p..pprRrp....',
    '......rRRr.p..',
    '....prRyRr....',
    '...prRyyRrp...',
    '..prRyxyRr..p.',
    '...prRyxyRrp..',
    '....prRyyRrp..',
    'p....rRyRrp...',
    '.p..prRRr.....',
    '...p.rRrpp....',
    '...p.pr...pp..',
    '..p..........p',
  ]),
  orb_tempo: layered(
    [solid(['...yyyyyy...', '.yygxxxxgyy.', '.ygxxIxxxgy.', 'ygxxxIxxxxgy', 'yxxxxIxxxxxy', 'yxxxxIxxxxxy', 'yxxxxIIIIxxy', 'yxxxxxxxxxxy', 'ogxxxxxxxxgo', '.ogxxxxxxgo.', '.oogxxxxgoo.', '...oooooo...']), 1, 1],
    [solid(['j..j..', 'jj.jj.', 'jjjjjj', 'jj.jj.', 'j..j..']), 7, 8],
  ),
  orb_flow: layered(
    [swing(6.5, 6.5, 7, 190, 350, 2.6, ['blue4', 'blue3', 'blue2'])],
    [swing(6.5, 6.5, 7, 10, 170, 2.6, ['blue4', 'blue3', 'blue2'])],
    [solid(['..m...', '..mm..', '.mwm..', '.mwmn.', 'mxmmnN', 'mxmmnN', '.mnnN.', '..NN..']), 4, 3],
  ),
  orb_miasma: layered(
    [solid([
      '...pppp.....',
      '.ppPPPPpp...',
      'pPPxPPPPPpp.',
      'pPPPPPPqPPPp',
      'qPPPqqPPPPPq',
      '.qqPPPqqPPq.',
      '...qqq..qq..',
    ]), 1, 0],
    [solid(['.p.', 'pPq', '.q.']), 2, 9],
    [solid(['.p.', 'pxq', 'pPq', '.q.']), 6, 9],
    [solid(['.p.', 'pPq', '.q.']), 10, 8],
  ),
  orb_nebula: layered(
    [swing(6.5, 6.5, 7, 180, 380, 2.4, ['plum1', 'plum2', 'plum2'])],
    [swing(6.5, 6.5, 7, 0, 200, 2.4, ['blue1', 'blue2', 'blue2'])],
    [swing(6.5, 6.5, 5, 100, 300, 2.2, ['plum3', 'rose'])],
    [swing(6.5, 6.5, 5, 280, 480, 2.2, ['blue3', 'blue4'])],
    [draw(['.yy.', 'yxxy', 'yxxy', '.yy.']), 5, 5],
    [SPARK, 0, 0],
    [SPARK, 11, 10],
    [draw(['x']), 11, 2],
    [draw(['y']), 2, 12],
  ),
};

const FIST = solid(['.zzss...', 'zszszs..', 'zsSsSsS.', 'ssssssSS', 'zssssSSS', '.sssSSS.', '..ssSS..']);
const SMALL_FIST = solid(['.zss.', 'zszsS', 'ssssS', '.sSS.']);
const beads = {
  beads_touch: layered(
    [solid(['...z.zz.z..', '..zszszszs.', '..zszszszs.', 'z.zszszszs.', 'zszssssssss', '.zssssssssS', '..ssssssssS', '...ssssssS.', '....AAAA...']), 0, 5],
    [draw(['..j..', '..j..', 'jjxjj', '..j..', '..j..']), 9, 0],
    [draw(['.j.', 'jxj', '.j.']), 2, 1],
    [draw(['j']), 7, 2],
    [draw(['j']), 12, 8],
  ),
  beads_chant: layered(
    [solid(['...RRRR...', '.RRrrrrrr.', 'RRrrrrrrrd', 'Rrrrrrrrrd', 'rIIIIIIIrd', 'rrrrrrrrdd', '.rrrrrddd.', '...dddd...']), 0, 5],
    [solid(['WW....', 'WWH...', '..HH..', '....HH']), 7, 1],
    [draw(['y..y', '.y..', '..y.']), 1, 0],
    [draw(['x', '.', 'x']), 12, 8],
  ),
  beads_circle: layered(
    [draw([
      '....jjjjjj....',
      '..jjJJJJJJjj..',
      '.jJJ......JJj.',
      '.jJ........Jj.',
      'jJ..........Jj',
      'jJ..........Jj',
      'jJ..........Jj',
      'jJ..........Jj',
      'jJ..........Jj',
      'jJ..........Jj',
      '.jJ........Jj.',
      '.jJJ......JJj.',
      '..jjJJJJJJjj..',
      '....jjjjjj....',
    ])],
    [solid(['..xx..', '..xx..', 'xxxxxx', 'xxxxxx', '..xx..', '..xx..']), 4, 4],
  ),
  beads_diamond_fist: layered(
    [draw(['y.....y.....y.', '.y....y....y..', '..y...y...y...', '..............', '..............', '..............', 'yyy.........yy', '..............', '..............', '..............', '..y...y...y...', '.y....y....y..', 'y.....y.....y.'])],
    [solid(['.yyggg...', 'ygygygo..', 'ygogogoo.', 'ggggggooo', 'yggggoooo', '.gggooo..', '..jJjJ...']), 3, 3],
  ),
  beads_mercy: layered(
    [draw(['y.....y.....y.', '..y...y...y...', '....y.y.y.....']), 0, 0],
    [solid([
      '.....xt......',
      '....xxtt.....',
      '.x..xttt..x..',
      '.xt.xttt.xtt.',
      '.xtxxtttxttR.',
      'xxttxtttttRRt',
      '.xtttxttRttR.',
      '..xttttttRR..',
      '...JJJJJJJ...',
    ]), 0, 4],
  ),
  beads_combo: layered([SMALL_FIST, 0, 0], [SMALL_FIST, 4, 5], [SMALL_FIST, 8, 10], [draw(['y.y', '...', 'y.y']), 8, 1], [draw(['y.y', '...', 'y.y']), 0, 10]),
  beads_diamond_body: layered(
    [draw(['.....yyyy.....', '...yy....yy...', '..y........y..', '..y........y..', '..y........y..', '..y........y..', '...y......y...']), 0, 0],
    [solid(['....gg....', '...yggo...', '...yggo...', '....go....', '..yggggo..', '.yggggggo.', '.yggggggo.', '.ygoggogo.', 'ygggooggo.', 'yggggggggo', '.oooooooo.']), 2, 2],
  ),
  beads_hundred_eight: layered(
    [draw(['....r....r....', '..............', '..............', '..............', 'r............r', '..............', '..............', '..............', '..............', 'r............r', '..............', '..............', '..............', '....r....r....'])],
    ...[[6, 0], [9, 1], [11, 4], [11, 7], [9, 10], [6, 11], [3, 10], [1, 7], [1, 4], [3, 1]].map(([x, y]) => [solid(['jJ', 'Ji']), x, y]),
    [solid(['zss.', 'zszS', 'sssS', '.SS.']), 5, 5],
  ),
};

const groups = { glaive, katana, twin, great, guard, staff, bow, orb, beads };

export const weaponSkillIcons = Object.fromEntries(
  Object.entries(groups).flatMap(([group, icons]) =>
    Object.entries(icons).map(([key, drawing]) => [key, plate(PLATES[group], new Canvas(INNER, INNER).blit(drawing))]),
  ),
);
