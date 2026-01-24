import { Canvas } from './canvas.mjs';

const ATLAS_WIDTH = 512;
/** 오래된 휴대폰 GPU도 받아 주는 텍스처 한 변의 크기. */
const MAX_HEIGHT = 2048;
const MARGIN = 1;

/** 바깥 한 칸을 가장자리 색으로 늘려 확대할 때 옆 그림이나 빈칸이 비치지 않게 한다. */
function extrude(canvas) {
  const out = new Canvas(canvas.width + 2, canvas.height + 2);
  const clamp = (value, max) => Math.max(0, Math.min(max, value));
  for (let y = 0; y < out.height; y++) {
    for (let x = 0; x < out.width; x++) {
      out.set(x, y, canvas.get(clamp(x - 1, canvas.width - 1), clamp(y - 1, canvas.height - 1)));
    }
  }
  return out;
}

/** 높은 그림부터 선반에 꽂듯 채운다. 이웃한 그림 사이는 항상 2픽셀 떨어진다. */
export function packAtlas(frames, image) {
  const order = [...frames].sort(
    ([a, { canvas: ca }], [b, { canvas: cb }]) => cb.height - ca.height || cb.width - ca.width || (a < b ? -1 : 1),
  );
  const spots = new Map();
  let [x, y, shelf] = [0, 0, 0];
  for (const [name, { canvas }] of order) {
    const [w, h] = [canvas.width + MARGIN * 2, canvas.height + MARGIN * 2];
    if (x + w > ATLAS_WIDTH) [x, y, shelf] = [0, y + shelf, 0];
    spots.set(name, { x: x + MARGIN, y: y + MARGIN });
    x += w;
    shelf = Math.max(shelf, h);
  }
  const height = y + shelf;
  if (height > MAX_HEIGHT) throw new Error(`atlas is ${height}px tall, limit is ${MAX_HEIGHT}`);

  const atlas = new Canvas(ATLAS_WIDTH, height);
  const entries = {};
  for (const [name, { canvas, anchor }] of frames) {
    const spot = spots.get(name);
    if (name.startsWith('tile/')) atlas.blit(extrude(canvas), spot.x - 1, spot.y - 1);
    else atlas.blit(canvas, spot.x, spot.y);
    const size = { w: canvas.width, h: canvas.height };
    entries[name] = {
      frame: { ...spot, ...size },
      rotated: false,
      trimmed: false,
      spriteSourceSize: { x: 0, y: 0, ...size },
      sourceSize: size,
      anchor,
    };
  }
  return {
    atlas,
    json: {
      frames: entries,
      meta: { image, format: 'RGBA8888', size: { w: ATLAS_WIDTH, h: height }, scale: '1', scaleMode: 'nearest' },
    },
  };
}
