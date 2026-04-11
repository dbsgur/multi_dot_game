import { Canvas } from '../lib/canvas.mjs';
import { INNER, draw, empty, layered, solid, swing } from './weapon-skills.mjs';

/** 필살기 아이콘 9개. 금테를 두르고 뒤에서 빛살이 뻗어, 바탕색이 같은 나머지 여덟과 한눈에 갈린다. */
const HALOS = {
  glaive: ['red1', 'red0'],
  katana: ['blue1', 'blue0'],
  twin: ['gold1', 'wood1'],
  great: ['ink3', 'ink2'],
  guard: ['leaf3', 'leaf1'],
  staff: ['plum1', 'plum0'],
  bow: ['jade1', 'jade1'],
  orb: ['ink3', 'ink'],
  beads: ['wood2', 'wood0'],
};
const RAYS = 16;

function crowned([ray, base], drawing) {
  const canvas = new Canvas(16, 16, base);
  for (let y = 0; y < 16; y++) {
    for (let x = 0; x < 16; x++) {
      const turn = Math.atan2(y - 7.5, x - 7.5) / (Math.PI * 2) + 1;
      if (Math.floor(turn * RAYS + 0.5) % 2) canvas.set(x, y, ray);
    }
  }
  canvas.rect(0, 0, 16, 1, 'gold3').rect(0, 0, 1, 16, 'gold3').rect(1, 15, 15, 1, 'gold1').rect(15, 1, 1, 15, 'gold1');
  for (const [x, y] of [[1, 1], [14, 1], [1, 14], [14, 14]]) canvas.set(x, y, 'gold2');
  for (const [x, y] of [[0, 0], [15, 0], [0, 15], [15, 15]]) canvas.set(x, y, 0);
  return canvas.blit(drawing, 1, 1);
}

/** 두 동강 나 어긋난 달. 벤 자리는 왼쪽 아래에서 오른쪽 위로 곧게 지난다. */
const cutMoon = () => {
  const canvas = empty();
  for (let y = 0; y < INNER; y++) {
    for (let x = 0; x < INNER; x++) {
      const side = x + y - 13;
      const [cx, cy] = side < 0 ? [7.4, 4.6] : [5.6, 8.4];
      const shade = Math.hypot(x - cx - 1.6, y - cy - 1.6);
      if (side === 0) canvas.set(x, y, 'paper3');
      else if (Math.abs(side) > 1 && Math.hypot(x - cx, y - cy) <= 5) canvas.set(x, y, shade > 4.6 ? 'paper3' : shade > 2.4 ? 'gold3' : 'gold2');
    }
  }
  return canvas;
};

/** 손바닥 뒤로 둥글게 펼친 수많은 손끝. */
const fingers = () => {
  const canvas = empty();
  for (let i = 0; i < 11; i++) {
    const angle = Math.PI * (0.88 + i * 0.124);
    const at = (r) => [6.5 + Math.cos(angle) * r, 7.5 + Math.sin(angle) * r];
    canvas.line(...at(4), ...at(6.4), 'gold1').line(...at(6.4), ...at(7.4), 'gold3');
  }
  return canvas;
};

const drawings = {
  glaive_ultimate: layered(
    [swing(9.5, 8.5, 9.6, 95, 285, 3.4, ['gold3', 'gold2', 'red2'])],
    [solid([
      '...........xx.',
      '.........xxxwx',
      '........xxwwwx',
      '.......xxwwwmx',
      '......xxwwwmm.',
      '......xwwwmmn.',
      '.....xxwwmmn..',
      '.....xwwmmngg.',
      '.....ggwmng...',
      '.....ygggr....',
      '....hk.g.rr...',
      '...hk.....r...',
      '..hk..........',
      '.hk...........',
    ])],
  ),
  katana_ultimate: cutMoon(),
  twin_ultimate: solid([
    '......xx......',
    '..x...xw...x..',
    '..xx..xw..xx..',
    '..xwx.xw.xwx..',
    '...xw.xw.xw...',
    'x..xwx.w.xwx.x',
    'xx..xw.w.wx.xx',
    '.xwx.xwwwx.xw.',
    '..xwx.ww.xwx..',
    '...xwggggwx...',
    '....ggRRgg....',
    '...gg.rr.gg...',
    '..rr..rr..rr..',
    '..r...r....r..',
  ]),
  great_ultimate: draw([
    '....aa........',
    '...aabI..bc...',
    '...abbIR.bbc..',
    '..aabbIyRIbc..',
    '..abbcIRyIbbc.',
    '.aabbbIyRIbbc.',
    '.abbcIRyIbbbcc',
    'aabbbbIyRIbbbc',
    'abbbcIRyyRIbbc',
    'abbbIRyxxyRIbc',
    'bbcIRyxxxxyRIc',
    '.IIRyyxxyyyRII',
    'aaI.RR.RR.RIbb',
    'bc.a..bb..a.bc',
  ]),
  guard_ultimate: layered(
    // 금테 방패를 뚫고 가로세로로 뻗는 빛의 십자.
    [solid(['gggggggggg', 'gRrr..rrro', 'grrr..rrro', 'grrr..rrro', 'g........o', 'g........o', 'grrr..rrdo', '.grr..rdo.', '..gr..do..', '...g..o...', '....go....']), 2, 2],
    [draw([
      '......xx......',
      '......xx......',
      '......xx......',
      '......xx......',
      '.....yxxy.....',
      '....yyxxyy....',
      'xxxxxxxxxxxxxx',
      'xxxxxxxxxxxxxx',
      '....yyxxyy....',
      '.....yxxy.....',
      '......xx......',
      '......xx......',
      '......xx......',
      '......xx......',
    ])],
  ),
  staff_ultimate: layered(
    [draw([
      '..............',
      '..............',
      '..............',
      '..............',
      '.y..pyxxyp..y.',
      'yg..pyxxyp..gy',
      '.yy.pyxxyp.yy.',
      '..g.pyxxyp.g..',
      '.yy.pyxxyp.yy.',
      '.g..pyxxyp..g.',
      '...ppyxxypp...',
      '.pppyxxxxyppp.',
      'pp.yyxxxxyy.pp',
      '.ppppyyyypppp.',
    ])],
    [solid(['...aaaa.aa..', '.aabbbaabbb.', 'aabbbbbbbbbc', 'bbbccbbbccbc', '.ccccccccccc']), 1, 0],
  ),
  bow_ultimate: layered(
    // 뒤로는 빛바랜 화살이 하늘을 메운다.
    ...[[-5, -3], [4, -6], [9, -1], [-3, 7], [4, 10]].map(([x, y]) => [draw(['.....jj', '....jj.', '...J...', '..J....', 'jJ.....', 'jj.....']), x, y]),
    ...[[0, -1], [5, 5]].map(([x, y]) => [
      solid(['.......gyy', '.....rgyg.', '.....RRg..', '....WRRr..', '...WK.....', 'x.WK......', 'xxK.......', 'xxx.......', 'wxxx......']),
      x,
      y,
    ]),
  ),
  orb_ultimate: layered(
    [draw([
      '..............',
      '..............',
      '..............',
      '..............',
      '..............',
      '.........j....',
      '..j..j..jL..j.',
      '.jL.jL..l..jL.',
      '.l..l..j...l..',
      '...j..jL.j....',
      'j.jL..l.jL..j.',
      'L.l.....l..jL.',
      'v.L.l.L..L.l.L',
      'LlllLLllvlLlll',
    ])],
    [solid(['...ppp..pp..', '.ppPPPppPPp.', 'pPPPPPPPPPPq', 'PPPqPPPPqPPq', '.qqqqqqqqqq.']), 1, 0],
  ),
  beads_ultimate: layered(
    [fingers()],
    [solid(['...y.yy.y.', '..ygygygyg', '..ygygygyg', 'y.yggggggg', 'yyggyyyggo', '.ygygggygo', '..gygggyoo', '...ggyyoo.', '...rRRRr..']), 1, 4],
  ),
};

export const ultimateIcons = Object.fromEntries(
  Object.entries(drawings).map(([key, drawing]) => [key, crowned(HALOS[key.split('_')[0]], drawing)]),
);
