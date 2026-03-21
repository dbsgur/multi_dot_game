import { Container, Mesh, MeshGeometry, type Texture } from 'pixi.js';
import type { WorldMap } from '../game/map';
import type { Tile } from '../game/tiles';
import type { Frame, Sheet } from './sheet';
import { type Camera, TILE_PX } from './viewport';

const CHUNK = 16;
/** 다시 볼 때를 위해 두는 덩어리의 수. 가장 넓은 화면에 걸치는 것은 스물네 개다. */
export const KEPT_CHUNKS = 96;

interface Quad {
  frame: Frame;
  /** 월드 픽셀. */
  x: number;
  y: number;
  /** 가로와 세로를 바꿔 그린다. 빛이 드는 왼쪽 위는 그대로다. */
  transposed?: boolean;
}

interface Chunk {
  ground: Container;
  /** 캐릭터를 가릴 수 있어 줄마다 따로 y 순서에 넣는 나무와 사람. */
  rows: Mesh[];
}

/** 화면에 걸치는 16×16칸 덩어리만 만들어 그린다. */
export class Terrain {
  readonly ground = new Container({ isRenderGroup: true });
  /** 뒤에 있을수록 나중에 본 것이다. */
  private readonly chunks = new Map<number, Chunk>();
  private shown = new Set<Chunk>();
  private tint = 0xffffff;

  constructor(
    private readonly map: Pick<WorldMap, 'tile'>,
    private readonly sheet: Sheet,
    private readonly texture: Texture,
    private readonly sorted: Container,
  ) {}

  update(camera: Camera): void {
    const { left, top, right, bottom } = camera.visibleTiles();
    const next = new Set<Chunk>();
    // 큰 나무는 위와 옆 칸으로 튀어나오므로 한 칸씩 넓게 본다.
    for (let cy = chunkOf(top); cy <= chunkOf(bottom + 1); cy++) {
      for (let cx = chunkOf(left - 1); cx <= chunkOf(right + 1); cx++) next.add(this.chunk(cx, cy));
    }
    for (const chunk of this.shown) {
      if (next.has(chunk)) continue;
      this.ground.removeChild(chunk.ground);
      if (chunk.rows.length > 0) this.sorted.removeChild(...chunk.rows);
    }
    for (const chunk of next) {
      if (this.shown.has(chunk)) continue;
      for (const row of chunk.rows) row.tint = this.tint;
      this.ground.addChild(chunk.ground);
      if (chunk.rows.length > 0) this.sorted.addChild(...chunk.rows);
    }
    this.shown = next;
    this.forget();
  }

  /** 땅과 나무만 `tint`로 물들인다. 캐릭터와 이펙트는 그대로라 또렷해진다. */
  dye(tint: number): void {
    if (tint === this.tint) return;
    this.tint = tint;
    this.ground.tint = tint;
    for (const { rows } of this.shown) for (const row of rows) row.tint = tint;
  }

  private chunk(cx: number, cy: number): Chunk {
    const key = cy * 0x10000 + cx;
    const chunk = this.chunks.get(key) ?? this.build(cx * CHUNK, cy * CHUNK);
    // 뺐다가 넣어 맨 뒤로 보낸다.
    this.chunks.delete(key);
    this.chunks.set(key, chunk);
    return chunk;
  }

  /** 오래 안 본 것부터 버린다. 보이는 것은 모두 맨 뒤에 있다. */
  private forget(): void {
    for (const [key, chunk] of this.chunks) {
      if (this.chunks.size <= KEPT_CHUNKS || this.shown.has(chunk)) return;
      this.chunks.delete(key);
      discard(chunk);
    }
  }

  private build(left: number, top: number): Chunk {
    const floor: Quad[] = [];
    const rows: Mesh[] = [];
    for (let y = top; y < top + CHUNK; y++) {
      const standing: Quad[] = [];
      for (let x = left; x < left + CHUNK; x++) this.placeTile(x, y, floor, standing);
      if (standing.length > 0) {
        const row = this.mesh(standing);
        row.zIndex = (y + 1) * TILE_PX;
        rows.push(row);
      }
    }
    const ground = new Container();
    if (floor.length > 0) ground.addChild(this.mesh(floor));
    return { ground, rows };
  }

  private placeTile(x: number, y: number, floor: Quad[], standing: Quad[]): void {
    const tile = this.map.tile(x, y);
    if (!tile) return;
    const { name } = tile;
    const add = (quads: Quad[], frameName: string) => {
      const picked = this.sheet.variantAt(frameName, x, y);
      if (picked) quads.push(this.quad(picked, x, y));
      return picked !== null;
    };

    if (tile.building) {
      const front = this.isFront(tile, x, y) ? this.frontName(tile, x, y) : null;
      if (front !== null && this.sheet.has(front)) {
        floor.push(this.quad(front, x, y));
        return;
      }
      add(floor, `tile/${name}`);
      if (this.map.tile(x, y - 1) !== tile) add(floor, `prop/${name}_ridge`);
      return;
    }
    if (tile.bridge && this.runsSideways(tile, x, y)) {
      floor.push({ ...this.quad(this.sheet.variantAt(`tile/${name}`, x, y)!, x, y), transposed: true });
      return;
    }
    if (tile.on_barren) {
      const under = this.barrenGroundNear(x, y);
      if (under && add(floor, `tile/${under}`) && add(floor, `prop/${name}`)) return;
    }
    add(floor, `tile/${tile.ground ?? name}`);
    if (!tile.on_barren) add(standing, `prop/${name}`);
  }

  private isFront(building: Tile, x: number, y: number): boolean {
    return this.map.tile(x, y) === building && this.map.tile(x, y + 1) !== building;
  }

  /** 앞면 한 줄의 가운데 칸은 문이다. 여기서 `#1`은 변형이 아니다. */
  private frontName(building: Tile, x: number, y: number): string {
    let left = x;
    let right = x;
    while (this.isFront(building, left - 1, y)) left -= 1;
    while (this.isFront(building, right + 1, y)) right += 1;
    return `prop/${building.name}_front${x === (left + right) >> 1 ? '#1' : ''}`;
  }

  /** 옆으로 건너는 다리인지. 다리는 직사각형이고 긴 쪽으로 건넌다. 널빤지는 위아래로 건너는 다리에 맞게 그려져 있다. */
  private runsSideways(bridge: Tile, x: number, y: number): boolean {
    const reach = (dx: number, dy: number) => {
      let n = 0;
      while (this.map.tile(x + dx * (n + 1), y + dy * (n + 1)) === bridge) n += 1;
      return n;
    };
    return reach(-1, 0) + reach(1, 0) > reach(0, -1) + reach(0, 1);
  }

  /** 옆 칸의 맨땅. 돌은 제 바닥이 풀이라 풀이 아닌 곳에서는 이것을 깔아 준다. */
  private barrenGroundNear(x: number, y: number): string | null {
    for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1]] as const) {
      const near = this.map.tile(x + dx, y + dy);
      if (near?.barren) return near.name;
    }
    return null;
  }

  private quad(name: string, x: number, y: number): Quad {
    const frame = this.sheet.frame(name);
    // 타일은 칸의 왼쪽 위, 세워 그리는 것은 칸의 아래 가운데가 기준이다.
    return {
      frame,
      x: (x + frame.anchorX) * TILE_PX - frame.w * frame.anchorX,
      y: (y + frame.anchorY) * TILE_PX - frame.h * frame.anchorY,
    };
  }

  private mesh(quads: Quad[]): Mesh {
    const { width, height } = this.sheet.canvas;
    const positions = new Float32Array(quads.length * 8);
    const uvs = new Float32Array(quads.length * 8);
    const indices = new Uint32Array(quads.length * 6);
    quads.forEach(({ frame, x, y, transposed }, i) => {
      const u = frame.x / width;
      const v = frame.y / height;
      const u2 = (frame.x + frame.w) / width;
      const v2 = (frame.y + frame.h) / height;
      positions.set([x, y, x + frame.w, y, x + frame.w, y + frame.h, x, y + frame.h], i * 8);
      uvs.set(transposed ? [u, v, u, v2, u2, v2, u2, v] : [u, v, u2, v, u2, v2, u, v2], i * 8);
      const first = i * 4;
      indices.set([first, first + 1, first + 2, first, first + 2, first + 3], i * 6);
    });
    return new Mesh({
      geometry: new MeshGeometry({ positions, uvs, indices }),
      texture: this.texture,
    });
  }
}

function chunkOf(tile: number): number {
  return Math.floor(tile / CHUNK);
}

/** 그래픽 카드에 올린 것까지 돌려준다. */
function discard({ ground, rows }: Chunk): void {
  for (const mesh of [...(ground.children as Mesh[]), ...rows]) {
    const { geometry } = mesh;
    mesh.destroy();
    geometry.destroy(true);
  }
  ground.destroy();
}
