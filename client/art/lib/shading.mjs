import { random } from './random.mjs';

// 모든 그림의 빛은 왼쪽 위에서 온다.
const LIGHT = [-0.5, -0.68, 0.54];

export const lambert = (nx, ny) => {
  const nz = Math.sqrt(Math.max(0, 1 - nx * nx - ny * ny));
  return nx * LIGHT[0] + ny * LIGHT[1] + nz * LIGHT[2];
};

/** 0~1 밝기를 어두운 색부터 늘어놓은 ramp의 한 칸으로 바꾼다. */
export const tone = (ramp, value) => ramp[Math.max(0, Math.min(ramp.length - 1, Math.floor(value * ramp.length)))];

/**
 * 잎 뭉치. blobs는 [cx, cy, rx, ry]이고 뒤에서 앞 순서다.
 * 두 칸짜리 얼룩으로 밝기를 흔들어 매끈한 공처럼 보이지 않게 한다.
 */
export function foliage(canvas, blobs, ramp, { seed, exposure }) {
  const rng = random(seed);
  const speckle = Array.from({ length: canvas.width * canvas.height }, () => rng.next() - 0.5);
  for (const [cx, cy, rx, ry] of blobs) {
    for (let y = Math.floor(cy - ry); y <= cy + ry; y++) {
      for (let x = Math.floor(cx - rx); x <= cx + rx; x++) {
        const [nx, ny] = [(x - cx) / rx, (y - cy) / ry];
        const jitter = speckle[((y >> 1) * canvas.width + ((x + (y >> 1)) >> 1)) % speckle.length];
        if (nx * nx + ny * ny > 1 + jitter * 0.25 || !canvas.inside(x, y)) continue;
        canvas.set(x, y, tone(ramp, 0.5 + exposure + lambert(nx * 0.95, ny * 0.95) * 0.48 + jitter * 0.3));
      }
    }
  }
  return canvas;
}
