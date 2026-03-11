import { crc32, deflateSync } from 'node:zlib';

const INDEXED = 3;
const RGB = 2;
const RGBA = 6;

function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type, 'latin1'), data]);
  const out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(data.length, 0);
  body.copy(out, 4);
  out.writeUInt32BE(crc32(body), body.length + 4);
  return out;
}

function encode(width, height, colorType, bytesPerPixel, pixels, extraChunks) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, colorType, 0, 0, 0], 8);

  const stride = width * bytesPerPixel;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) raw.set(pixels.subarray(y * stride, (y + 1) * stride), y * (stride + 1) + 1);

  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    ...extraChunks,
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** pixels는 한 칸에 색 번호 1바이트, rgba는 번호 순서의 색. */
export const encodeIndexed = (width, height, pixels, rgba) =>
  encode(width, height, INDEXED, 1, pixels, [
    chunk('PLTE', Buffer.from(rgba.flatMap(([r, g, b]) => [r, g, b]))),
    chunk('tRNS', Buffer.from(rgba.map(([, , , a]) => a))),
  ]);

export const encodeRgb = (width, height, pixels) => encode(width, height, RGB, 3, pixels, []);

export const encodeRgba = (width, height, pixels) => encode(width, height, RGBA, 4, pixels, []);
