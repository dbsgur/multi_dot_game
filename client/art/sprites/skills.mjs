import { Canvas, sprite } from '../lib/canvas.mjs';

const SIZE = 16;

/** 먹 테두리를 두른 네모 바탕. 위쪽이 밝고 아래가 어둡다. */
function plate(light, face, dark, drawing) {
  const canvas = new Canvas(SIZE, SIZE, 'ink').rect(1, 1, 14, 14, face).rect(1, 1, 14, 1, light).rect(1, 1, 1, 13, light);
  canvas.rect(2, 14, 13, 1, dark).rect(14, 2, 1, 13, dark);
  for (const [x, y] of [[0, 0], [15, 0], [0, 15], [15, 15]]) canvas.set(x, y, 0);
  return canvas.blit(drawing, 1, 1);
}

export const skillIcons = {
  heavy_strike: plate(
    'red2', 'red1', 'red0',
    sprite(
      [
        '..............',
        '..........hh..',
        '.....gg..hh...',
        '......gghh....',
        '.......gg.....',
        '......wmgg....',
        '.....wmd.g....',
        '....wmd.......',
        '...wmd........',
        '.ywmd.y.......',
        '..wd.y........',
        'yyyyyy.yy.....',
        '..y..y........',
        '.y..y..y......',
      ],
      { h: 'wood3', g: 'gold1', w: 'paper3', m: 'blue4', d: 'blue3', y: 'gold3' },
    ).outline('ink'),
  ),
  whirl: plate(
    'blue2', 'blue1', 'blue0',
    sprite(
      [
        '..............',
        '.....wwwww....',
        '...wwwwwwwww..',
        '..www....wwww.',
        '.www........w.',
        '.ww......hh...',
        '.ww....gg.....',
        '.mm...dgg.....',
        '.mm..wd....m..',
        '..mmwd....mm..',
        '..mmmm...mmm..',
        '....mmmmmm....',
        '......mm......',
        '..............',
      ],
      { w: 'paper3', m: 'blue4', d: 'blue3', g: 'gold2', h: 'wood4' },
    ),
  ),
  iron_guard: plate(
    'straw3', 'straw2', 'straw1',
    sprite(
      [
        '..............',
        '..llllllllll..',
        '..lssssssssd..',
        '..lsgggggGsd..',
        '..lsgssssgsd..',
        '..lsgsRRsgsd..',
        '..lsgRrrRgsd..',
        '..lsgRrrRgsd..',
        '..lsgsRRsgsd..',
        '..llsgssgsdd..',
        '...lssggssd...',
        '....lssssd....',
        '.....dddd.....',
        '..............',
      ],
      { l: 'stone3', s: 'stone2', d: 'stone1', g: 'gold2', G: 'gold1', R: 'red2', r: 'red3' },
    ).outline('ink'),
  ),
  fireball: plate(
    'plum1', 'plum0', 'ink2',
    sprite(
      [
        '..............',
        '.........r.r..',
        '.....r..rr.r..',
        '...r.rrrRr....',
        '...rrRRRRrr...',
        '..rrRROORRr...',
        '..rRROyyOOr...',
        '.rrROyxxyOr...',
        '.rRROyxxyOr...',
        '.rRROyyyyOr...',
        '.rrRROOOORr...',
        '..rrRRRRRr....',
        '...rrrrrr.....',
        '..............',
      ],
      { r: 'red1', R: 'red2', O: 'gold1', y: 'gold2', x: 'gold3' },
    ),
  ),
  frost_field: plate(
    'blue3', 'blue2', 'blue1',
    sprite(
      [
        '......ww......',
        '.....wwww.....',
        '..w...ww...w..',
        '..ww..ww..ww..',
        '...ww.ww.ww...',
        '.w..wwbbww..w.',
        'wwwwwbxxbwwwww',
        'wwwwwbxxbwwwww',
        '.w..wwbbww..w.',
        '...ww.ww.ww...',
        '..ww..ww..ww..',
        '..w...ww...w..',
        '.....wwww.....',
        '......ww......',
      ],
      { w: 'paper3', b: 'blue4', x: 'blue3' },
    ),
  ),
  healing_breeze: plate(
    'jade2', 'jade1', 'leaf0',
    sprite(
      [
        '..............',
        '......ww......',
        '.....w..w..LL.',
        '........w.LlLg',
        '.wwwwwwww.Llgg',
        '..........lgg.',
        '..LL..ww......',
        '.LlLgw..w.....',
        '.Llgg...w.....',
        '..gg.wwww.....',
        '.........LL...',
        '..wwwww.LlLg..',
        '.w......Llgg..',
        '.........gg...',
      ],
      { w: 'paper3', L: 'leaf5', l: 'jade3', g: 'leaf3' },
    ),
  ),
};
