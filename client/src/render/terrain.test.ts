import { Container, type Mesh, type MeshGeometry, Texture } from 'pixi.js';
import { describe, expect, it, vi } from 'vitest';
import type { WorldMap } from '../game/map';
import { TILES, type Tile } from '../game/tiles';
import { type Frame, Sheet } from './sheet';
import { KEPT_CHUNKS, Terrain } from './terrain';
import { Camera, TILE_PX } from './viewport';

const named = (name: string) => TILES.find((tile) => tile.name === name)!;
/** 다른 타일 위에 서는 것. */
const LANTERN: Tile = { id: 200, name: 'lantern', walkable: false, color: '#000000', ground: 'path' };
/** 이름만 다른 또 하나의 건물. */
const SHRINE: Tile = { ...named('house'), id: 201, name: 'shrine' };

const NAMES = [
  ...['grass', 'path', 'dirt', 'rock', 'tree', 'bridge', 'house', 'shrine'].map((name) => `tile/${name}`),
  ...['rock', 'tree', 'lantern'].map((name) => `prop/${name}`),
  ...['house', 'shrine'].flatMap((name) => ['ridge', 'front', 'front#1'].map((part) => `prop/${name}_${part}`)),
];
const WIDTH = NAMES.length * TILE_PX;
const frames = new Map<string, Frame>(
  NAMES.map((name, i) => {
    const [anchorX, anchorY] = name.startsWith('prop/') ? [0.5, 1] : [0, 0];
    return [name, { x: i * TILE_PX, y: 0, w: TILE_PX, h: TILE_PX, anchorX, anchorY }];
  }),
);
const sheet = new Sheet({ width: WIDTH, height: TILE_PX } as HTMLCanvasElement, frames, {});

function terrainOf(tile: WorldMap['tile']) {
  const sorted = new Container();
  return { terrain: new Terrain({ tile }, sheet, Texture.EMPTY, sorted), sorted };
}

/** 가장 넓게 보이는 화면. */
function cameraAt(x: number, y: number): Camera {
  const camera = new Camera();
  camera.resize(1024, 512);
  camera.follow({ x, y });
  return camera;
}

/** 칸마다 무엇을 어떤 차례로 그렸는지. 눕혀 그린 것에는 `*`가 붙는다. */
function piecesOf(meshes: Mesh[]): Record<string, string[]> {
  const pieces: Record<string, string[]> = {};
  for (const { geometry } of meshes) {
    const { positions, uvs } = geometry as MeshGeometry;
    for (let i = 0; i < positions.length; i += 8) {
      const spot = `${positions[i]! / TILE_PX},${positions[i + 1]! / TILE_PX}`;
      const name = NAMES[Math.round((uvs[i]! * WIDTH) / TILE_PX)]!;
      (pieces[spot] ??= []).push(uvs[i] === uvs[i + 2] ? `${name}*` : name);
    }
  }
  return pieces;
}

/** `camera`에 걸친 덩어리들이 그린 것. */
function look({ terrain, sorted }: ReturnType<typeof terrainOf>, camera: Camera) {
  terrain.update(camera);
  return { floor: piecesOf(floorsOf(terrain)), standing: piecesOf(sorted.children as Mesh[]) };
}

function floorsOf(terrain: Terrain): Mesh[] {
  return terrain.ground.children.flatMap(({ children }) => children as Mesh[]);
}

/** 글자 하나가 칸 하나인 맵을 그린다. */
function paint(rows: string[], legend: Record<string, Tile>) {
  return look(terrainOf((x, y) => legend[rows[y]?.[x] ?? ''] ?? null), cameraAt(8, 8));
}

describe('타일을 그리는 법', () => {
  it('바닥이 따로 있는 것은 그 바닥을 깔고 위에 세운다', () => {
    const { floor, standing } = paint(['l'], { l: LANTERN });
    expect(floor).toEqual({ '0,0': ['tile/path'] });
    expect(standing).toEqual({ '0,0': ['prop/lantern'] });
  });

  it('바닥이 같이 그려진 나무는 제 바닥 위에 세운다', () => {
    const { floor, standing } = paint(['T'], { T: named('tree') });
    expect(floor).toEqual({ '0,0': ['tile/tree'] });
    expect(standing).toEqual({ '0,0': ['prop/tree'] });
  });

  it('건물은 지붕과 용마름과 앞면으로 나누고 앞면 가운데에 문을 낸다', () => {
    const { floor, standing } = paint(['HHHSS', 'HHHSS'], { H: named('house'), S: SHRINE });
    expect(floor).toEqual({
      '0,0': ['tile/house', 'prop/house_ridge'],
      '1,0': ['tile/house', 'prop/house_ridge'],
      '2,0': ['tile/house', 'prop/house_ridge'],
      '3,0': ['tile/shrine', 'prop/shrine_ridge'],
      '4,0': ['tile/shrine', 'prop/shrine_ridge'],
      '0,1': ['prop/house_front'],
      '1,1': ['prop/house_front#1'],
      '2,1': ['prop/house_front'],
      '3,1': ['prop/shrine_front#1'],
      '4,1': ['prop/shrine_front'],
    });
    expect(standing).toEqual({});
  });

  it('돌은 옆 칸이 맨땅이면 그 바닥에 놓고 아니면 제 바닥에 놓는다', () => {
    const { floor, standing } = paint(['Rd.R'], { R: named('rock'), d: named('dirt'), '.': named('grass') });
    expect(floor['0,0']).toEqual(['tile/dirt', 'prop/rock']);
    expect(floor['3,0']).toEqual(['tile/rock']);
    expect(standing).toEqual({});
  });

  it('옆으로 건너는 다리는 눕혀 그린다', () => {
    const bridge = { b: named('bridge') };
    expect(paint(['bb', 'bb', 'bb'], bridge).floor['0,0']).toEqual(['tile/bridge']);
    expect(paint(['bbb', 'bbb'], bridge).floor['0,0']).toEqual(['tile/bridge*']);
  });
});

describe('땅 덩어리', () => {
  const [tree, grass] = [named('tree'), named('grass')];
  const forest = () => terrainOf((x, y) => ((x + y) % 5 === 0 ? tree : grass));
  /** 서로 겹치지 않는 화면들. */
  const screen = (n: number) => cameraAt(n * 96, 0);

  it('오래 안 본 것부터 버리고 그래픽 메모리까지 돌려준다', () => {
    const { terrain, sorted } = forest();
    terrain.update(screen(0));
    const freed = vi.fn();
    const buffers = [...floorsOf(terrain), ...(sorted.children as Mesh[])].flatMap(({ geometry }) => geometry.buffers);
    for (const buffer of buffers) buffer.on('destroy', freed);

    const screens = Math.floor(KEPT_CHUNKS / terrain.ground.children.length);
    for (let n = 1; n < screens; n++) terrain.update(screen(n));
    expect(freed).not.toHaveBeenCalled();
    for (let n = screens; n < screens * 2; n++) terrain.update(screen(n));
    expect(freed).toHaveBeenCalledTimes(buffers.length);
  });

  it('다시 본 것은 새로 본 것으로 친다', () => {
    const { terrain } = forest();
    terrain.update(screen(0));
    const [mesh] = floorsOf(terrain);
    for (let n = 1; n < 20; n++) {
      terrain.update(screen(n));
      terrain.update(screen(0));
    }
    expect(floorsOf(terrain)[0]).toBe(mesh);
  });

  it('화면에 걸친 것은 아무리 많아도 버리지 않는다', () => {
    const { terrain } = forest();
    terrain.update({ visibleTiles: () => ({ left: 0, top: 0, right: 255, bottom: 255 }) } as Camera);
    expect(terrain.ground.children.length).toBeGreaterThan(KEPT_CHUNKS);
    expect(floorsOf(terrain).some(({ destroyed }) => destroyed)).toBe(false);
  });

  it('버린 곳에 돌아가도 처음 볼 때와 똑같이 그린다', () => {
    const traveled = forest();
    for (let n = 0; n < 20; n++) traveled.terrain.update(screen(n));
    for (let n = 0; n < 20; n++) expect(look(traveled, screen(n))).toEqual(look(forest(), screen(n)));
  });
});
