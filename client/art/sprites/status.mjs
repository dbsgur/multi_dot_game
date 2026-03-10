import { outlinedSprite } from '../lib/canvas.mjs';

const INK = {
  x: 'paper3', w: 'blue5', m: 'blue4', n: 'blue3', N: 'blue2', U: 'blue1',
  y: 'gold3', g: 'gold2', o: 'gold1', R: 'red3', r: 'red2', d: 'red1', D: 'red0',
  p: 'plum3', P: 'plum2', q: 'plum1', j: 'jade3', J: 'jade2', i: 'jade1', L: 'leaf5', l: 'leaf4', v: 'leaf2',
  K: 'wood4', h: 'wood3', H: 'wood2', k: 'wood1', a: 'stone3', b: 'stone2', c: 'stone1', e: 'ink',
};
/** 8×8 그림에 외곽선을 둘러 10×10. 좋은 효과는 금빛과 옥빛, 나쁜 효과는 보라와 붉은색이 눈에 먼저 든다. */
const mark = (rows) => outlinedSprite(rows, INK, 'ink');

export const statusIcons = {
  atk_up: mark(['.x....y.', 'xwm..yyg', 'xwm.yyyg', 'xwm..yg.', 'xwm..yg.', 'xwm..yg.', 'ggo.....', '.k......']),
  def_up: mark(['mmmm..y.', 'mnnN.yyg', 'mnnNyyyg', 'mnnN.yg.', 'mnnN.yg.', '.mN..yg.', '..N.....', '........']),
  atk_down: mark(['.a......', 'abc.....', 'abc..pP.', 'abc..pP.', 'abc..pP.', 'abc.ppPq', 'HHk..pP.', '.k....q.']),
  def_down: mark(['aa.b....', 'ab.bc...', '.ab.c.pP', 'ab.bc.pP', 'abb.c.pP', '.a.c.ppP', '..b...pP', '........']),
  haste: mark(['y..y....', 'yy.yy...', 'gyygyy..', '.gyygyy.', 'gyygyy..', 'yg.yg...', 'g..g....', '........']),
  slow: mark(['........', '..KKK...', '.KhhhKb.', 'KhKKhhb.', 'KhKhhHbb', '.hhhHaab', 'bbaaaab.', '.bbbbb..']),
  root: mark(['.aaa....', 'ab.bb...', 'ab.bb...', '.bbb.a..', '....bbb.', '...bxabc', '...babbc', '....ccc.']),
  stun: mark(['...yy...', '...yy...', 'yyyyyyyy', '.yyggyy.', '..yggy..', '.yyggyy.', '.yg..gy.', '.g....g.']),
  freeze: mark(['...x....', '...xw...', '.x.xwn.x', '.xnxwnxn', '.xnxwnxn', 'xwnxwnwn', 'xwnwmnwN', '.nNNnNN.']),
  burn: mark(['...r....', '..rr.r..', '.rRr.rr.', '.rRRrRr.', 'rRgggRRr', 'rRgyygRr', '.rgyygr.', '..rrrr..']),
  bleed: mark(['...r....', '...r....', '..rRr...', '.rRrrd..', '.rRrrd.r', '.rrrdd.d', '..ddd...', '........']),
  poison: mark(['.LLLLL..', 'LxllllL.', 'LeelleeL', 'LeelleeL', 'vlleellv', '.vllllv.', '.LelelL.', '..v.v.v.']),
  taunt: mark(['..r..r..', '..r..r..', 'rrr..rrr', '........', '........', 'rrr..rrr', '..r..r..', '..r..r..']),
  reduce: mark(['gggggggg', 'gyyyyyyo', 'gyyyyyyo', 'gyeeeeyo', 'gyyyyyyo', '.gyyyyo.', '..gyyo..', '...oo...']),
  reflect: mark(['mm......', 'mnN..r..', 'mnN..Rr.', 'mnNRRRRr', 'mnNrrrrr', 'mnN..rr.', 'mnN..r..', '.N......']),
  shield: mark(['..mmmm..', '.mxxnnm.', 'mxxnnnnm', 'mxnNNnnm', 'mnnNNnnm', 'mnnnnnxm', '.mnnnxm.', '..mmmm..']),
  regen: mark(['...jj...', '...jJ...', '...jJ.j.', 'jjjjJjjj', 'jJJJJJJi', '...jJ...', '.j.jJ...', '...Ji...']),
  rain: mark(['.pp.ppp.', 'pPPpPPPp', 'qqqqqqqq', '........', '..j..j..', '.jL.jL.j', 'jL.jL.jL', 'l..l..l.']),
};
