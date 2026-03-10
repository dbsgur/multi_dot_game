import { Container, Mesh, MeshGeometry, type Texture } from 'pixi.js';
import type { WorldMap } from '../game/map';
import type { Frame, Sheet } from './sheet';
import { type Camera, TILE_PX } from './viewport';

const CHUNK = 16;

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
  private readonly chunks = new Map<number, Chunk>();
  private shown = new Set<Chunk>();
  private tint = 0xffffff;

  constructor(
    private readonly map: WorldMap,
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
    let chunk = this.chunks.get(key);
    if (!chunk) {
      chunk = this.build(cx * CHUNK, cy * CHUNK);
      this.chunks.set(key, chunk);
    }
    return chunk;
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
    const name = this.map.tileName(x, y);
    if (name === null) return;
    const add = (quads: Quad[], frameName: string) => {
      const picked = this.sheet.variantAt(frameName, x, y);
      if (picked) quads.push(this.quad(picked, x, y));
      return picked !== null;
    };

    if (name === 'house') {
      const front = this.isHouseFront(x, y) ? this.houseFrontName(x, y) : null;
      if (front !== null && this.sheet.has(front)) {
        floor.push(this.quad(front, x, y));
        return;
      }
      add(floor, 'tile/house');
      if (this.map.tileName(x, y - 1) !== 'house') add(floor, 'prop/house_ridge');
      return;
    }
    if (name === 'bridge' && this.runsSideways(x, y)) {
      floor.push({ ...this.quad(this.sheet.variantAt('tile/bridge', x, y)!, x, y), transposed: true });
      return;
    }
    if (name === 'rock') {
      const under = this.barrenGroundNear(x, y);
      if (under && add(floor, `tile/${under}`) && add(floor, 'prop/rock')) return;
    }
    add(floor, `tile/${name}`);
    if (name !== 'rock') add(standing, `prop/${name}`);
  }

  private isHouseFront(x: number, y: number): boolean {
    return this.map.tileName(x, y) === 'house' && this.map.tileName(x, y + 1) !== 'house';
  }

  /** 앞면 한 줄의 가운데 칸은 문이다. 여기서 `#1`은 변형이 아니다. */
  private houseFrontName(x: number, y: number): string {
    let left = x;
    let right = x;
    while (this.isHouseFront(left - 1, y)) left -= 1;
    while (this.isHouseFront(right + 1, y)) right += 1;
    return x === (left + right) >> 1 ? 'prop/house_front#1' : 'prop/house_front';
  }

  /** 옆으로 건너는 다리인지. 다리는 직사각형이고 긴 쪽으로 건넌다. 널빤지는 위아래로 건너는 다리에 맞게 그려져 있다. */
  private runsSideways(x: number, y: number): boolean {
    const reach = (dx: number, dy: number) => {
      let n = 0;
      while (this.map.tileName(x + dx * (n + 1), y + dy * (n + 1)) === 'bridge') n += 1;
      return n;
    };
    return reach(-1, 0) + reach(1, 0) > reach(0, -1) + reach(0, 1);
  }

  /** `tile/rock`은 풀 바닥이라 풀이 아닌 곳에서는 옆 칸의 바닥을 깔아 준다. */
  private barrenGroundNear(x: number, y: number): string | null {
    for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1]] as const) {
      const near = this.map.tileName(x + dx, y + dy);
      if (near && BARREN.has(near)) return near;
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

const BARREN = new Set(['dry_grass', 'dirt', 'ash', 'cracked', 'altar']);

function chunkOf(tile: number): number {
  return Math.floor(tile / CHUNK);
}
