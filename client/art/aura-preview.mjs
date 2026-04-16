import { Board } from './lib/board.mjs';

const TILE = 16;
/** 오라가 묻히기 쉬운 땅들. */
const GROUNDS = ['grass', 'plaza', 'dry_grass', 'ash', 'water'];
const HERO = 'person/0/katana/down/0';
/** 한 사람이 차지하는 칸. 위로는 가장 큰 불꽃의 높이다. */
const ROOM = { w: 9, up: 10, down: 3 };

/** 오라마다 땅을 바꿔 가며 몸 뒤에 깔아 본 검토용 한 장. 차례로 다른 장면을 쓴다. */
export function drawAuraPreview(frames, auras) {
  const rows = GROUNDS.length * (ROOM.up + ROOM.down);
  const board = new Board(auras.size * ROOM.w * TILE, rows * TILE, 'ink');
  const place = (name, x, y) => {
    const { canvas, anchor } = frames.get(name);
    board.draw(canvas, x - Math.round(anchor.x * canvas.width), y - Math.round(anchor.y * canvas.height));
  };
  GROUNDS.forEach((ground, row) => {
    const top = row * (ROOM.up + ROOM.down);
    for (let y = top; y < top + ROOM.up + ROOM.down; y++) {
      for (let x = 0; x < auras.size * ROOM.w; x++) place(`tile/${ground}`, x * TILE, y * TILE);
    }
    [...auras.values()].forEach((paints, i) => {
      const [x, y] = [(i + 0.5) * ROOM.w * TILE, (top + ROOM.up) * TILE];
      for (const [dy, line] of paints[(row * 5) % paints.length].rows) {
        for (const [dx, [r, g, b, a]] of line) board.blend(x + dx, y + dy, [r / a, g / a, b / a, a * 255]);
      }
      place('ui/shadow', x, y - 2);
      place(HERO, x, y);
    });
  });
  return board.toPng();
}
