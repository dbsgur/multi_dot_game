import { MAP_SIZE, type WorldMap } from '../game/map';
import type { World } from '../game/world';
import { ZONES, zoneIndexAt } from '../game/zones';
import { TILE_COLORS } from '../render/tile-colors';
import { h, setText } from './dom';

const ZONE_LINES = ['#fbf5e3', '#b5bd86', '#e8b650', '#e08d64'];

export class Minimap {
  readonly element: HTMLElement;
  private readonly canvas = h('canvas', {
    width: MAP_SIZE,
    height: MAP_SIZE,
    attrs: { role: 'img', 'aria-label': '지도' },
  });
  private readonly zoneName = h('strong');
  private readonly detail = h('span');
  private readonly position = h('span');
  private readonly background: HTMLCanvasElement;

  constructor(map: WorldMap) {
    this.background = paintMap(map);
    this.element = h(
      'section',
      { className: 'minimap panel', attrs: { 'aria-label': '지도' } },
      this.canvas,
      h('p', {}, this.zoneName, this.detail, this.position),
    );
  }

  update({ me, entities }: World): void {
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
    for (const entity of entities.values()) {
      if (entity.kind !== 'player') continue;
      dot(entity.motion.x, entity.motion.y, 4, '#fbf5e3');
    }
    dot(me.x, me.y, 8, '#f9e294');
  }
}

function paintMap(map: WorldMap): HTMLCanvasElement {
  const canvas = h('canvas', { width: MAP_SIZE, height: MAP_SIZE });
  const ctx = canvas.getContext('2d')!;
  for (let y = 0; y < MAP_SIZE; y++) {
    for (let x = 0; x < MAP_SIZE; x++) {
      ctx.fillStyle = TILE_COLORS[map.tileName(x, y) ?? ''] ?? '#1d1a26';
      ctx.fillRect(x, y, 1, 1);
    }
  }
  ctx.lineWidth = 2;
  ZONES.forEach(({ from, to }, index) => {
    ctx.strokeStyle = ZONE_LINES[index]!;
    ctx.strokeRect(from, from, to - from + 1, to - from + 1);
  });
  return canvas;
}
