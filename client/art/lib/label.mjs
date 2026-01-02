import { Canvas } from './canvas.mjs';

// 검토용 이름표에만 쓰는 3×5 글자. 한 줄이 한 글자의 위에서 아래 다섯 줄이다.
const GLYPHS = {
  a: '.x. x.x xxx x.x x.x', b: 'xx. x.x xx. x.x xx.', c: '.xx x.. x.. x.. .xx', d: 'xx. x.x x.x x.x xx.',
  e: 'xxx x.. xx. x.. xxx', f: 'xxx x.. xx. x.. x..', g: '.xx x.. x.x x.x .xx', h: 'x.x x.x xxx x.x x.x',
  i: 'xxx .x. .x. .x. xxx', j: '..x ..x ..x x.x .x.', k: 'x.x x.x xx. x.x x.x', l: 'x.. x.. x.. x.. xxx',
  m: 'x.x xxx xxx x.x x.x', n: 'xx. x.x x.x x.x x.x', o: '.x. x.x x.x x.x .x.', p: 'xx. x.x xx. x.. x..',
  q: '.x. x.x x.x .xx ..x', r: 'xx. x.x xx. x.x x.x', s: '.xx x.. .x. ..x xx.', t: 'xxx .x. .x. .x. .x.',
  u: 'x.x x.x x.x x.x xxx', v: 'x.x x.x x.x x.x .x.', w: 'x.x x.x xxx xxx x.x', x: 'x.x x.x .x. x.x x.x',
  y: 'x.x x.x .x. .x. .x.', z: 'xxx ..x .x. x.. xxx',
  0: 'xxx x.x x.x x.x xxx', 1: '.x. xx. .x. .x. xxx', 2: 'xx. ..x .x. x.. xxx', 3: 'xx. ..x .x. ..x xx.',
  4: 'x.x x.x xxx ..x ..x', 5: 'xxx x.. xx. ..x xx.', 6: '.xx x.. xxx x.x xxx', 7: 'xxx ..x .x. .x. .x.',
  8: 'xxx x.x xxx x.x xxx', 9: 'xxx x.x xxx ..x xx.', '/': '..x ..x .x. x.. x..', _: '... ... ... ... xxx',
  '#': 'x.x xxx x.x xxx x.x', ' ': '... ... ... ... ...',
};

export const labelWidth = (text) => text.length * 4 - 1;

export function label(text, color) {
  const canvas = new Canvas(labelWidth(text), 5);
  [...text].forEach((char, i) => {
    if (!GLYPHS[char]) throw new Error(`label: no glyph for "${char}"`);
    canvas.map(GLYPHS[char].split(' '), { x: color }, i * 4, 0);
  });
  return canvas;
}
