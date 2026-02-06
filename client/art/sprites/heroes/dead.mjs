import { Canvas, sprite } from '../../lib/canvas.mjs';

/** 쓰러진 자리에 떠오르는 혼불. 무기에 상관없이 같은 그림을 쓴다. */
export const deadPlayer = new Canvas(16, 24).ellipse(7.5, 21.5, 5, 1.6, 'shadow').blit(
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
