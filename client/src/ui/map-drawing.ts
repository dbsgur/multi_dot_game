import { BOSS } from '../game/data';
import { MAP, type WorldMap } from '../game/map';
import { TILES } from '../game/tiles';
import type { Boss } from '../game/world';
import { ZONES, type Zone } from '../game/zones';
import { h } from './dom';

interface Spot {
  x: number;
  y: number;
}

const INK = '#1d1a26';
const PAPER = '#fbf5e3';
export const ME = '#f9e294';
/** 안전지대와 가운데 땅의 구역은 어려워질수록 붉고, 바깥 땅은 모두 같다. */
const ZONE_LINES = [PAPER, '#b5bd86', '#e8b650', '#e08d64'];
const OUTER_LINE = '#ae93bd';

/** 맵 전체를 한 칸 1픽셀로 칠한 그림. 작은 지도와 큰 지도가 함께 쓴다. */
export function paintMap({ cells }: WorldMap): HTMLCanvasElement {
  const canvas = h('canvas', { width: MAP.width, height: MAP.height });
  const ctx = canvas.getContext('2d')!;
  const image = ctx.createImageData(MAP.width, MAP.height);
  const pixels = new Uint32Array(image.data.buffer);
  const colors = pixelColors();
  for (let i = 0; i < cells.length; i++) pixels[i] = colors[cells[i]!]!;
  ctx.putImageData(image, 0, 0);
  return canvas;
}

/** 타일 번호마다의 색. 한 칸을 한 번에 옮기게 네 바이트를 묶어 둔다. */
function pixelColors(): Uint32Array {
  const colors = new Uint32Array(256);
  const bytes = new Uint8Array(colors.buffer);
  const rgba = (color: string) => [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16)).concat(255);
  for (let id = 0; id < colors.length; id++) bytes.set(rgba(INK), id * 4);
  for (const { id, color } of TILES) bytes.set(rgba(color), id * 4);
  return colors;
}

/** 지도 위에 표시를 그린다. 자리는 맵의 칸으로 받고, 크기는 화면의 픽셀로 받는다. */
export class MapPen {
  /**
   * `left`, `top`은 캔버스의 왼쪽 위에 놓이는 칸. `scale`은 한 칸이 캔버스의 몇 픽셀인지.
   * `unit`은 화면의 1픽셀이 캔버스의 몇 픽셀인지.
   */
  constructor(
    private readonly ctx: CanvasRenderingContext2D,
    private readonly left: number,
    private readonly top: number,
    private readonly scale = 1,
    private readonly unit = 1,
  ) {}

  /**
   * `picture`를 깔고 구역마다 테두리를 두른다. `hatched`에 든 구역에는 빗금을 친다.
   * 앞에 있는 구역이 이기므로 뒤에서부터 그려 덮는다.
   */
  ground(picture: HTMLCanvasElement, hatched?: ReadonlySet<Zone>): void {
    const { ctx } = this;
    const { width, height } = ctx.canvas;
    ctx.fillStyle = INK;
    ctx.fillRect(0, 0, width, height);
    ctx.lineWidth = this.unit;
    // 키울 때는 칸의 모서리를 살리고, 줄일 때는 가는 길이 사라지지 않게 섞는다.
    ctx.imageSmoothingEnabled = this.scale < 1;
    ctx.imageSmoothingQuality = 'high';
    for (const zone of [...ZONES].reverse()) {
      for (const [left, top, right, bottom] of zone.rects) {
        const [x, y] = [this.toX(left), this.toY(top)];
        const [w, d] = [this.toX(right + 1) - x, this.toY(bottom + 1) - y];
        const from = [left - MAP.left, top - MAP.top, right - left + 1, bottom - top + 1] as const;
        ctx.drawImage(picture, ...from, x, y, w, d);
        if (hatched?.has(zone)) {
          ctx.fillStyle = this.hatch;
          ctx.fillRect(x, y, w, d);
        }
        ctx.strokeStyle = ZONE_LINES[zone.rank] ?? OUTER_LINE;
        const inset = this.unit / 2;
        ctx.strokeRect(x + inset, y + inset, w - this.unit, d - this.unit);
      }
    }
  }

  /** 테두리가 있는 네모. 사람이다. */
  dot(spot: Spot, size: number, color: string): void {
    const [x, y] = this.at(spot);
    const square = (side: number) => {
      const from = Math.floor(side / 2);
      this.ctx.fillRect(x - from, y - from, side, side);
    };
    this.ctx.fillStyle = INK;
    square((size + 2) * this.unit);
    this.ctx.fillStyle = color;
    square(size * this.unit);
  }

  /** 끝이 내 자리에 닿는 핀. 밑의 글자를 되도록 가리지 않는다. */
  me(spot: Spot): void {
    const { ctx, unit } = this;
    const [x, y] = this.at(spot);
    for (const [color, border] of [[INK, 1.5], [ME, 0]] as const) {
      this.shape(spot, color, [[0, border * 2], [-4 - border, -9], [4 + border, -9]]);
      ctx.beginPath();
      ctx.arc(x, y - 11 * unit, (5 + border) * unit, 0, Math.PI * 2);
      ctx.fill();
    }
    this.shape(spot, INK, [[-2, -11], [0, -13], [2, -11], [0, -9]]);
  }

  /** 테두리 없는 작은 점이라 색을 구별하지 못해도 사람과 다르게 보인다. */
  monster(spot: Spot): void {
    const [x, y] = this.at(spot);
    this.ctx.fillStyle = '#8c3739';
    this.ctx.fillRect(x - this.unit, y - this.unit, 2 * this.unit, 2 * this.unit);
  }

  /** 나타나기 전에는 빈 마름모다. */
  boss(spot: Spot, isAlive: boolean): void {
    const diamond = (r: number) => [[0, -r], [r, 0], [0, r], [-r, 0]] as const;
    this.shape(spot, INK, diamond(6));
    this.shape(spot, '#e08d64', diamond(5));
    if (!isAlive) this.shape(spot, INK, diamond(2.5));
  }

  /** 지붕이 있는 집. 안전지대다. */
  home(spot: Spot): void {
    const house = (r: number) =>
      [[0, -r - 1], [r + 1, 0], [r - 1, 0], [r - 1, r], [1 - r, r], [1 - r, 0], [-r - 1, 0]] as const;
    this.shape(spot, INK, house(5));
    this.shape(spot, PAPER, house(4));
  }

  /** `arrow` 쪽을 가리키는 세모. 땅과 땅 사이의 문이다. */
  gate(spot: Spot, arrow: string): void {
    const turn = '→↓←↑'.indexOf(arrow) * (Math.PI / 2);
    const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
    const triangle = (r: number) =>
      ([[r, 0], [-r * 0.7, -r], [-r * 0.7, r]] as const).map(
        ([x, y]) => [x * cos - y * sin, x * sin + y * cos] as const,
      );
    this.shape(spot, INK, triangle(6));
    this.shape(spot, PAPER, triangle(4));
  }

  private shape(spot: Spot, color: string, corners: readonly (readonly [number, number])[]): void {
    const { ctx } = this;
    const [x, y] = this.at(spot);
    ctx.fillStyle = color;
    ctx.beginPath();
    for (const [dx, dy] of corners) ctx.lineTo(x + dx * this.unit, y + dy * this.unit);
    ctx.fill();
  }

  private get hatch(): CanvasPattern {
    const size = Math.round(10 * this.unit);
    const tile = h('canvas', { width: size, height: size });
    const ctx = tile.getContext('2d')!;
    ctx.strokeStyle = 'rgb(224 141 100 / 45%)';
    ctx.lineWidth = this.unit;
    // 모서리에서 끊기지 않게 양옆의 줄도 긋는다.
    for (const shift of [-size, 0, size]) {
      ctx.moveTo(shift, size);
      ctx.lineTo(shift + size, 0);
    }
    ctx.stroke();
    return ctx.createPattern(tile, 'repeat')!;
  }

  /** 칸의 한가운데. */
  private at({ x, y }: Spot): [number, number] {
    return [this.toX(x + 0.5), this.toY(y + 0.5)];
  }

  private toX(x: number): number {
    return Math.round((x - this.left) * this.scale);
  }

  private toY(y: number): number {
    return Math.round((y - this.top) * this.scale);
  }
}

/** 보스가 있는 자리. 나타나기 전에는 제단이다. */
export function bossMark(boss: Boss | null): { spot: Spot; isAlive: boolean } {
  return boss && boss.id !== 0 ? { spot: boss, isAlive: true } : { spot: BOSS, isAlive: false };
}
