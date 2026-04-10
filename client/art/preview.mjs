import { Board } from './lib/board.mjs';
import { label, labelWidth } from './lib/label.mjs';

const WIDTH = 1500;
const PAD = 10;
const LABEL_HEIGHT = 18;
const HEADING_HEIGHT = 40;

const SECTIONS = [
  ['tile', 'ink2', 'paper1'],
  ['fringe', 'ink2', 'paper1'],
  ['prop', 'leaf3', 'ink'],
  ['player', 'leaf3', 'ink'],
  ['monster', 'leaf3', 'ink'],
  ['boss', 'stone1', 'paper2'],
  ['item', 'paper1', 'ink'],
  ['skill', 'paper1', 'ink'],
  ['status', 'leaf3', 'ink'],
  ['fx', 'stone1', 'paper2'],
  ['ui', 'leaf3', 'ink'],
];

/** 넓은 이펙트만 줄여 놓는다. 몬스터는 가장 큰 것(76)도 나머지와 같은 배율로 견주게 둔다. */
const scaleOf = (canvas) => (canvas.width > 76 ? 2 : 4);

/** 모든 그림을 묶음별로 늘어놓은 검토용 한 장. */
export function drawPreview(frames) {
  const placed = [];
  const bands = [];
  let top = 0;
  for (const [group, background, ink] of SECTIONS) {
    const start = top;
    placed.push({ canvas: label(group, ink), x: PAD, y: top + PAD, scale: 4 });
    let [x, y, row] = [PAD, top + HEADING_HEIGHT, 0];
    for (const [name, { canvas }] of frames) {
      if (!name.startsWith(`${group}/`)) continue;
      const text = name.slice(group.length + 1);
      const scale = scaleOf(canvas);
      const width = Math.max(canvas.width * scale, labelWidth(text) * 2);
      if (x + width + PAD > WIDTH) [x, y, row] = [PAD, y + row, 0];
      placed.push({ canvas, x, y, scale }, { canvas: label(text, ink), x, y: y + canvas.height * scale + 4, scale: 2 });
      x += width + PAD;
      row = Math.max(row, canvas.height * scale + LABEL_HEIGHT + PAD);
    }
    top = y + row + PAD;
    bands.push([start, top - start, background]);
  }

  const board = new Board(WIDTH, top, 'ink');
  for (const [y, height, background] of bands) board.fill(0, y, WIDTH, height, background);
  for (const { canvas, x, y, scale } of placed) board.draw(canvas, x, y, scale);
  return board.toPng();
}
