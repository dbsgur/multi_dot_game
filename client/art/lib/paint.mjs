/** 색을 자유롭게 섞는 반투명 그림. 기준점 (0, 0)에서 사방으로 끝없이 넓다. */
export class Paint {
  /** 줄마다 x → [r, g, b, a]. 색에는 투명도를 이미 곱해 두었다. */
  rows = new Map();

  mix(x, y, color, opacity) {
    const alpha = Math.min(1, opacity);
    if (alpha <= 0) return;
    let row = this.rows.get(y);
    if (!row) this.rows.set(y, (row = new Map()));
    const under = row.get(x) ?? [0, 0, 0, 0];
    row.set(x, [...color, 1].map((value, i) => value * alpha + under[i] * (1 - alpha)));
  }
}

/** 장면들을 모두 담는 크기로 잘라 같은 간격으로 늘어놓는다. 이웃한 장면 사이는 비워 둔다. */
export function packStrip(paints, columns) {
  const xs = paints.flatMap(({ rows }) => [...rows.values()].flatMap((row) => [...row.keys()]));
  const ys = paints.flatMap(({ rows }) => [...rows.keys()]);
  const least = (values) => values.reduce((a, b) => Math.min(a, b));
  const most = (values) => values.reduce((a, b) => Math.max(a, b));
  const [left, top] = [least(xs) - 1, least(ys) - 1];
  const [w, h] = [most(xs) - left + 2, most(ys) - top + 2];
  const [width, height] = [w * columns, h * Math.ceil(paints.length / columns)];
  const pixels = new Uint8Array(width * height * 4);
  paints.forEach(({ rows }, i) => {
    const [originX, originY] = [(i % columns) * w - left, Math.floor(i / columns) * h - top];
    for (const [y, row] of rows) {
      for (const [x, [r, g, b, a]] of row) {
        const at = ((originY + y) * width + originX + x) * 4;
        pixels.set([r, g, b].map((value) => Math.min(255, Math.max(0, Math.round(value / a)))), at);
        pixels[at + 3] = Math.round(a * 255);
      }
    }
  });
  return { width, height, pixels, w, h, columns, frames: paints.length, footX: -left, footY: -top };
}
