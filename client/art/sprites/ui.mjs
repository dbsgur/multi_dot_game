import { Canvas, sprite } from '../lib/canvas.mjs';

/** 몸의 폭에 맞춰 고르는 그림자. 앞의 것이 사람과 작은 몬스터의 것이고, 뒤의 둘은 우주의 큰 몬스터의 것이다. */
const shadows = [[16, 8], [22, 10], [28, 10], [34, 12], [44, 14], [56, 16]].map(([width, height]) => {
  const [rx, ry] = [(width - 1) / 2, (height - 1) / 2];
  return new Canvas(width, height).ellipse(rx, ry, rx, ry, 'shadow');
});

const targetCorner = sprite(
  [
    '....kkkkk.',
    '..kkrrrrk.',
    '.krrRkkk..',
    'krRkk.....',
    'krk.......',
    'kk........',
  ],
  { k: 'ink', r: 'red2', R: 'red3' },
);
const target = new Canvas(20, 12);
target.blit(targetCorner).blit(targetCorner.flipX(), 10, 0);
for (let y = 0; y < 6; y++) for (let x = 0; x < 20; x++) target.set(x, 11 - y, target.get(x, y));

const chatTail = sprite(['kwwwwwk', '.kwwwk.', '..kwk..', '..kwk..', '...k...'], { k: 'ink', w: 'paper3' });

const BUTTON = {
  x: 'paper3', A: 'paper1', a: 'stone3', b: 'stone2', c: 'stone1', e: 'ink3', k: 'ink',
  y: 'gold3', g: 'gold2', o: 'gold1', R: 'red3', r: 'red2', d: 'red1', D: 'red0',
  W: 'wood5', w: 'wood4', h: 'wood3', H: 'wood2', u: 'wood1',
  m: 'blue4', n: 'blue3', N: 'blue2', j: 'jade3', J: 'jade2', i: 'jade1', p: 'plum3',
};
/** 단추에 넣는 16×16 아이콘. */
const button = (rows) => sprite(rows, BUTTON).outline('ink');

/** 매듭지은 복주머니. */
const bag = button([
  '................',
  '....r..rr..r....',
  '....Rr.Rr.rr....',
  '.....RrRrrd.....',
  '......rrrd......',
  '..y..gggggo..y..',
  '..gy..rrrd..yg..',
  '...g.RRrrrd.g...',
  '....RRrrrrrd....',
  '...RRrryyrrrd...',
  '...RrrygygrrdD..',
  '...RrrrygyrrdD..',
  '...rrrrryrrrdD..',
  '....rrrrrrrdD...',
  '.....ddddddD....',
  '................',
]);
/** 손에 든 무기와 예비 무기를 맞바꾸는 두 화살표. */
const swap = button([
  '................',
  '........y.......',
  '........yy......',
  '..yyyyyyyyy.....',
  '..yggggggggy....',
  '..yoooooogo.....',
  '........go......',
  '........o.......',
  '.......j........',
  '......jJ........',
  '.....jJjjjjjjj..',
  '....jJJJJJJJJi..',
  '.....iJiiiiiii..',
  '......iJ........',
  '.......i........',
  '................',
]);
/** 차양을 친 난전. */
const shop = button([
  '................',
  '.rrxxrrxxrrxxr..',
  '.RrxxRrxxRrxxd..',
  '.RrxARrxARrxAd..',
  '.rrxArrxArrxAd..',
  '..d.A.d.A.d.A...',
  '..h..........H..',
  '..h..gg..jj..H..',
  '..h.gyog.jJi.H..',
  '..h.gog..JJi.H..',
  '.WWWWWWWWWWWWw..',
  '.whhhhhhhhhhhH..',
  '.wHhhHhhHhhHhH..',
  '.wHhhHhhHhhHhH..',
  '.HHHHHHHHHHHHu..',
  '................',
]);
const anvil = button([
  '................',
  '.........bb.....',
  '........abbb....',
  '.......habbbc...',
  '......h..bbc....',
  '.....h....c.....',
  '..y.h...........',
  '...y.y..........',
  '.y.yyy..........',
  'aaaaaaaaaaaab...',
  '.abbbbbbbbbbc...',
  '...abbbbbcc.....',
  '.....bbbc.......',
  '....abbbcc......',
  '...abbbbbcc.....',
  '................',
]);
/** 붉은 느낌표를 찍은 신고장. */
const report = button([
  '................',
  '..wwwwwwwwwww...',
  '..WxxxxxxxxxW...',
  '...xxxxxxxxx....',
  '...xxxrrrxxA....',
  '...xxxrrrxxA....',
  '...xxxrrrxxA....',
  '...xxxrrrxxA....',
  '...xxxxrxxxA....',
  '...xxxxrxxxA....',
  '...xxxxxxxxA....',
  '...xxxxrxxxA....',
  '...xxxxrxxxA....',
  '..wwwwwwwwwww...',
  '..WxxxxxxxxxW...',
  '................',
]);
const lock = button([
  '................',
  '.....aaaaa......',
  '....ab...bc.....',
  '....ab...bc.....',
  '....ab...bc.....',
  '....ab...bc.....',
  '..yyyyyyyyyyy...',
  '..yggggggggoo...',
  '..yggggkgggoo...',
  '..ygggkkkggoo...',
  '..ygggkkkggoo...',
  '..yggggkgggoo...',
  '..yggggkgggoo...',
  '..yggggggggoo...',
  '..oooooooooo....',
  '................',
]);
/** 전념 표시. 한곳으로 모이는 세 갈래 불꽃을 금테에 담았다. */
const focus = button([
  '................',
  '......yyyy......',
  '....yygrrgyy....',
  '...ygDrRrDDgy...',
  '..ygDDrRrDDDgy..',
  '..gDDrRRrrDDDg..',
  '.ygDDrRyRrDDDgo.',
  '.yDrDrRyyRrDrDo.',
  '.yDrrRyxyRrrrDo.',
  '.ygDrRyxxyRrDgo.',
  '..gDrRyxxyRrDg..',
  '..ygDrRyyRrDgo..',
  '...ygDrrrrDgo...',
  '....yggDDggo....',
  '......oooo......',
  '................',
]);

export const ui = { shadows, target, chat_tail: chatTail, bag, swap, shop, anvil, report, lock, focus };
