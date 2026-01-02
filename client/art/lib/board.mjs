import { RGBA, colorIndex } from '../palette.mjs';
import { encodeRgb } from './png.mjs';

/** 검토용 그림판. 반투명 색을 실제 화면처럼 섞어 그린다. */
export class Board {
  constructor(width, height, background) {
    this.width = width;
    this.height = height;
    this.pixels = new Uint8Array(width * height * 3);
    this.fill(0, 0, width, height, background);
  }

  fill(x, y, width, height, color) {
    const rgba = RGBA[colorIndex(color)];
    for (let j = y; j < y + height; j++) for (let i = x; i < x + width; i++) this.blend(i, j, rgba);
  }

  blend(x, y, [r, g, b, a]) {
    if (a === 0 || x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    const at = (y * this.width + x) * 3;
    const alpha = a / 255;
    this.pixels[at] = Math.round(this.pixels[at] * (1 - alpha) + r * alpha);
    this.pixels[at + 1] = Math.round(this.pixels[at + 1] * (1 - alpha) + g * alpha);
    this.pixels[at + 2] = Math.round(this.pixels[at + 2] * (1 - alpha) + b * alpha);
  }

  draw(canvas, x, y, scale = 1) {
    for (let j = 0; j < canvas.height * scale; j++) {
      for (let i = 0; i < canvas.width * scale; i++) {
        this.blend(x + i, y + j, RGBA[canvas.get(Math.floor(i / scale), Math.floor(j / scale))]);
      }
    }
  }

  enlarged(scale) {
    const out = new Board(this.width * scale, this.height * scale, 'ink');
    for (let y = 0; y < out.height; y++) {
      for (let x = 0; x < out.width; x++) {
        const from = (Math.floor(y / scale) * this.width + Math.floor(x / scale)) * 3;
        out.pixels.set(this.pixels.subarray(from, from + 3), (y * out.width + x) * 3);
      }
    }
    return out;
  }

  toPng() {
    return encodeRgb(this.width, this.height, this.pixels);
  }
}
