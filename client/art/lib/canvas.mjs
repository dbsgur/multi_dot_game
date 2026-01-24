import { colorIndex, darkerIndex } from '../palette.mjs';

const toIndex = (color) => (typeof color === 'number' ? color : colorIndex(color));

export class Canvas {
  constructor(width, height, fill) {
    this.width = width;
    this.height = height;
    this.pixels = new Uint8Array(width * height);
    if (fill) this.pixels.fill(toIndex(fill));
  }

  inside(x, y) {
    return x >= 0 && y >= 0 && x < this.width && y < this.height;
  }

  get(x, y) {
    return this.inside(x, y) ? this.pixels[y * this.width + x] : 0;
  }

  set(x, y, color) {
    if (this.inside(x, y)) this.pixels[y * this.width + x] = toIndex(color);
    return this;
  }

  rect(x, y, width, height, color) {
    for (let j = y; j < y + height; j++) for (let i = x; i < x + width; i++) this.set(i, j, color);
    return this;
  }

  line(x0, y0, x1, y1, color) {
    const steps = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0), 1);
    for (let i = 0; i <= steps; i++) {
      this.set(Math.round(x0 + ((x1 - x0) * i) / steps), Math.round(y0 + ((y1 - y0) * i) / steps), color);
    }
    return this;
  }

  ellipse(cx, cy, rx, ry, color) {
    for (let y = Math.floor(cy - ry); y <= cy + ry; y++) {
      for (let x = Math.floor(cx - rx); x <= cx + rx; x++) {
        if (((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1) this.set(x, y, color);
      }
    }
    return this;
  }

  /** 글자 그림을 찍는다. '.'은 투명. */
  map(rows, legend, dx = 0, dy = 0) {
    rows.forEach((row, y) => {
      if (row.length !== rows[0].length) {
        throw new Error(`pixel map row ${y} is ${row.length} wide, expected ${rows[0].length}: "${row}"`);
      }
      [...row].forEach((key, x) => {
        if (key === '.') return;
        if (!legend[key]) throw new Error(`pixel map row ${y}: no colour for "${key}" in "${row}"`);
        this.set(x + dx, y + dy, legend[key]);
      });
    });
    return this;
  }

  blit(source, dx = 0, dy = 0) {
    for (let y = 0; y < source.height; y++) {
      for (let x = 0; x < source.width; x++) {
        const color = source.get(x, y);
        if (color) this.set(x + dx, y + dy, color);
      }
    }
    return this;
  }

  flipX() {
    const out = new Canvas(this.width, this.height);
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) out.set(this.width - 1 - x, y, this.get(x, y));
    }
    return out;
  }

  flipY() {
    const out = new Canvas(this.width, this.height);
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) out.set(x, this.height - 1 - y, this.get(x, y));
    }
    return out;
  }

  /** 투명한 칸 중 그림에 상하좌우로 닿은 곳을 칠한다. */
  outline(color = 'ink') {
    const before = this.pixels.slice();
    const filled = (x, y) => this.inside(x, y) && before[y * this.width + x] !== 0;
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        if (filled(x, y)) continue;
        if (filled(x - 1, y) || filled(x + 1, y) || filled(x, y - 1) || filled(x, y + 1)) this.set(x, y, color);
      }
    }
    return this;
  }

  /** 땅에 드리운 그림자. 반투명 대신 같은 색 계열의 한 단계 어두운 색으로 바꾼다. */
  darkenEllipse(cx, cy, rx, ry) {
    for (let y = Math.floor(cy - ry); y <= cy + ry; y++) {
      for (let x = Math.floor(cx - rx); x <= cx + rx; x++) {
        if (this.inside(x, y) && ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1) {
          this.set(x, y, darkerIndex(this.get(x, y)));
        }
      }
    }
    return this;
  }
}

export const sprite = (rows, legend) => new Canvas(rows[0].length, rows.length).map(rows, legend);

/** 외곽선이 잘리지 않게 사방 한 칸을 넓혀 두른 그림. */
export const outlinedSprite = (rows, legend, color) =>
  new Canvas(rows[0].length + 2, rows.length + 2).map(rows, legend, 1, 1).outline(color);
