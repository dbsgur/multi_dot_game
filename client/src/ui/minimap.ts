import { BOSS } from '../game/data';
import { MAP, type WorldMap } from '../game/map';
import type { Npc } from '../game/npcs';
import { TILES } from '../game/tiles';
import type { World } from '../game/world';
import { ZONES, zoneIndexAt } from '../game/zones';
import { h, setText } from './dom';

/** 지도에서 보스 자리를 나타내는 마름모의 반지름. */
const BOSS_MARK = 9;
const ZONE_LINES = ['#fbf5e3', '#b5bd86', '#e8b650', '#e08d64'];

export class Minimap {
  readonly element: HTMLElement;
  private readonly canvas = h('canvas', {
    width: MAP.width,
    height: MAP.height,
    attrs: { role: 'img', 'aria-label': '지도' },
  });
  private readonly zoneName = h('strong');
  private readonly detail = h('span');
  private readonly position = h('span');
  private readonly background: HTMLCanvasElement;
  private readonly npcs: readonly Npc[];

  constructor(map: WorldMap) {
    this.background = paintMap(map);
    this.npcs = map.npcs.all;
    this.element = h(
      'section',
      { className: 'minimap panel', attrs: { 'aria-label': '지도' } },
      this.canvas,
      h('p', {}, this.zoneName, this.detail, this.position),
    );
  }

  update({ me, entities, boss }: World): void {
    const zone = ZONES[zoneIndexAt(me.x, me.y)]!;
    setText(this.zoneName, zone.name);
    setText(this.detail, zone.detail);
    setText(this.position, `${me.x}, ${me.y}`);

    const ctx = this.canvas.getContext('2d')!;
    const dot = (x: number, y: number, size: number, color: string) => {
      const half = size >> 1;
      ctx.fillStyle = '#1d1a26';
      ctx.fillRect(x - half - 1, y - half - 1, size + 2, size + 2);
      ctx.fillStyle = color;
      ctx.fillRect(x - half, y - half, size, size);
    };
    ctx.drawImage(this.background, 0, 0);
    // 몬스터는 테두리 없는 작은 점이라 색을 구별하지 못해도 사람과 다르게 보인다.
    ctx.fillStyle = '#8c3739';
    for (const { kind, motion } of entities.values()) {
      if (kind === 'monster') ctx.fillRect(motion.x - 1, motion.y - 1, 3, 3);
    }
    for (const { kind, motion } of entities.values()) {
      if (kind === 'player') dot(motion.x, motion.y, 4, '#fbf5e3');
    }
    // 사람이 몰려 있어도 찾아갈 수 있게 그 위에 찍는다.
    for (const { x, y } of this.npcs) dot(x, y, 6, '#92cfad');
    // 나타나기 전에는 제단 자리를 빈 마름모로 둔다.
    const alive = boss !== null && boss.id !== 0;
    const { x, y } = alive ? boss : BOSS;
    diamond(ctx, x, y, BOSS_MARK + 2, '#1d1a26');
    diamond(ctx, x, y, BOSS_MARK, '#e08d64');
    if (!alive) diamond(ctx, x, y, BOSS_MARK - 4, '#1d1a26');
    dot(me.x, me.y, 8, '#f9e294');
  }
}

function diamond(ctx: CanvasRenderingContext2D, x: number, y: number, radius: number, color: string) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.moveTo(x, y - radius);
  ctx.lineTo(x + radius, y);
  ctx.lineTo(x, y + radius);
  ctx.lineTo(x - radius, y);
  ctx.fill();
}

/** 타일 번호마다의 색. 한 칸을 한 번에 옮기게 네 바이트를 묶어 둔다. */
function pixelColors(): Uint32Array {
  const colors = new Uint32Array(256);
  const bytes = new Uint8Array(colors.buffer);
  const rgba = (color: string) => [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16)).concat(255);
  for (let id = 0; id < colors.length; id++) bytes.set(rgba('#1d1a26'), id * 4);
  for (const { id, color } of TILES) bytes.set(rgba(color), id * 4);
  return colors;
}

function paintMap({ cells }: WorldMap): HTMLCanvasElement {
  const canvas = h('canvas', { width: MAP.width, height: MAP.height });
  const ctx = canvas.getContext('2d')!;
  const image = ctx.createImageData(MAP.width, MAP.height);
  const pixels = new Uint32Array(image.data.buffer);
  const colors = pixelColors();
  for (let i = 0; i < cells.length; i++) pixels[i] = colors[cells[i]!]!;
  ctx.putImageData(image, 0, 0);
  ctx.lineWidth = 2;
  ZONES.forEach(({ rects }, index) => {
    ctx.strokeStyle = ZONE_LINES[index]!;
    for (const [left, top, right, bottom] of rects) {
      ctx.strokeRect(left, top, right - left + 1, bottom - top + 1);
    }
  });
  return canvas;
}
