import { Canvas, sprite } from '../lib/canvas.mjs';

const shadow = new Canvas(16, 8).ellipse(7.5, 3.5, 7.5, 3.5, 'shadow');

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

export const ui = { shadow, target, chat_tail: chatTail };
