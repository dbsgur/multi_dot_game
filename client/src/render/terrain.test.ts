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
  ...['grass', 'path', 'dirt', 'rock', 'tree', 'bridge', 'house', 'shrine', 'moss', 'wheat', 'marble', 'water', 'shop_npc', 'sky_hole', 'sky_hole_edge']
    .map((name) => `tile/${name}`),
  ...['rock', 'tree', 'lantern', 'signpost', 'shop_npc', 'shop_npc_east_town', 'gold_gate', 'gold_gate#1'].map((name) => `prop/${name}`),
  ...['house', 'shrine'].flatMap((name) => ['ridge', 'front', 'front#1'].map((part) => `prop/${name}_${part}`)),
  ...['grass', 'moss', 'wheat', 'path'].flatMap((name) => ['left', 'right', 'top', 'bottom'].map((side) => `fringe/${name}/${side}`)),
];
const WIDTH = NAMES.length * TILE_PX;
/** 칸 위로 솟지 않는 것. */
const FLAT = /^(tile|fringe)|rock|house|shrine/;
const frames = new Map<string, Frame>(
  NAMES.map((name, i) => {
    const [anchorX, anchorY] = name.startsWith('prop/') ? [0.5, 1] : [0, 0];
    return [name, { x: i * TILE_PX, y: 0, w: TILE_PX, h: FLAT.test(name) ? TILE_PX : TILE_PX * 2, anchorX, anchorY }];
  }),
);
const sheet = new Sheet({ width: WIDTH, height: TILE_PX * 2 } as HTMLCanvasElement, frames, {});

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

/** `left`, `top`에서 센 칸마다 무엇을 어떤 차례로 그렸는지. 눕혀 그린 것에는 `*`가 붙는다. */
function piecesOf(meshes: Mesh[], { left, top }: Corner): Record<string, string[]> {
  const pieces: Record<string, string[]> = {};
  for (const { geometry } of meshes) {
    const { positions, uvs } = geometry as MeshGeometry;
    for (let i = 0; i < positions.length; i += 8) {
      // 솟은 것도 발이 놓인 칸으로 센다.
      const spot = `${positions[i]! / TILE_PX - left},${positions[i + 5]! / TILE_PX - 1 - top}`;
      const name = NAMES[Math.round((uvs[i]! * WIDTH) / TILE_PX)]!;
      (pieces[spot] ??= []).push(uvs[i] === uvs[i + 2] ? `${name}*` : name);
    }
  }
  return pieces;
}

interface Corner {
  left: number;
  top: number;
}

const HOME: Corner = { left: 0, top: 0 };
const EAST_TOWN: Corner = { left: 320, top: 112 };
const EAST: Corner = { left: 256, top: 0 };

/** `camera`에 걸친 덩어리들이 그린 것. */
function look({ terrain, sorted }: ReturnType<typeof terrainOf>, camera: Camera, corner = HOME) {
  terrain.update(camera);
  return { floor: piecesOf(floorsOf(terrain), corner), standing: piecesOf(sorted.children as Mesh[], corner) };
}

function floorsOf(terrain: Terrain): Mesh[] {
  return terrain.ground.children.flatMap(({ children }) => children as Mesh[]);
}

/** 글자 하나가 칸 하나인 맵을 그린다. */
function paint(rows: string[], legend: Record<string, Tile>, corner = HOME) {
  const { left, top } = corner;
  const terrain = terrainOf((x, y) => legend[rows[y - top]?.[x - left] ?? ''] ?? null);
  return look(terrain, cameraAt(left + 8, top + 8), corner);
}

describe('타일을 그리는 법', () => {
  it('바닥이 따로 있는 것은 그 바닥을 깔고 위에 세운다', () => {
    const { floor, standing } = paint(['l'], { l: LANTERN });
    expect(floor).toEqual({ '0,0': ['tile/path'] });
    expect(standing).toEqual({ '0,0': ['prop/lantern'] });
  });

  it('다른 땅에 홀로 선 것은 그 땅에 세운다', () => {
    const legend = { l: LANTERN, d: named('dirt'), p: named('path') };
    expect(paint(['dl'], legend).floor['1,0']).toEqual(['tile/dirt']);
    expect(paint(['dlp'], legend).floor['1,0']).toEqual(['tile/path']);
    expect(paint(['dll'], legend).floor['1,0']).toEqual(['tile/path']);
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
    expect(floor['3,0']).toEqual(['tile/rock', 'prop/rock']);
    expect(standing).toEqual({});
  });

  it('팻말은 옆 칸의 걷는 땅에 세운다', () => {
    const { floor, standing } = paint(['~|p'], { '~': named('water'), '|': named('signpost'), p: named('path') });
    expect(floor['1,0']).toEqual(['tile/path']);
    expect(standing).toEqual({ '1,0': ['prop/signpost'] });
  });

  it('상인은 안전지대마다 옷이 다르고, 그 땅의 맨땅에 선다', () => {
    const legend = { s: named('shop_npc'), m: named('moss'), p: named('plaza') };
    expect(paint(['sm'], legend, EAST_TOWN)).toMatchObject({
      floor: { '0,0': ['tile/moss'] }, standing: { '0,0': ['prop/shop_npc_east_town'] },
    });
    expect(paint(['sp'], legend)).toMatchObject({
      floor: { '0,0': ['tile/shop_npc'] }, standing: { '0,0': ['prop/shop_npc'] },
    });
  });

  it('구멍의 위쪽 가장자리에는 딛고 선 땅의 두께가 보인다', () => {
    const { floor } = paint(['m', 'o', 'o'], { m: named('marble'), o: named('sky_hole') });
    expect(floor).toEqual({ '0,0': ['tile/marble'], '0,1': ['tile/sky_hole_edge'], '0,2': ['tile/sky_hole'] });
  });

  it('마주 선 문은 짝이 있는 쪽으로 연다', () => {
    const { standing } = paint(['G..G'], { G: named('gold_gate'), '.': named('marble') });
    expect(standing).toEqual({ '0,0': ['prop/gold_gate#1'], '3,0': ['prop/gold_gate'] });
  });

  it('옆으로 건너는 다리는 눕혀 그린다', () => {
    const bridge = { b: named('bridge') };
    expect(paint(['bb', 'bb', 'bb'], bridge).floor['0,0']).toEqual(['tile/bridge']);
    expect(paint(['bbb', 'bbb'], bridge).floor['0,0']).toEqual(['tile/bridge*']);
  });
});

describe('땅과 땅의 경계', () => {
  const legend = {
    '.': named('grass'), f: named('flowers'), m: named('moss'), w: named('wheat'), p: named('path'), T: named('tree'), H: named('house'),
  };

  it('높은 땅이 낮은 땅으로 넘어오고, 겹치면 높은 것이 위에 온다', () => {
    const { floor } = paint(['.m', 'wp'], legend, EAST);
    expect(floor).toEqual({
      '0,0': ['tile/grass'],
      '1,0': ['tile/moss', 'fringe/grass/left'],
      '0,1': ['tile/wheat', 'fringe/grass/top'],
      '1,1': ['tile/path', 'fringe/wheat/left', 'fringe/moss/top'],
    });
  });

  it('나무는 제 바닥의 술을 내고, 건물과 높이가 같은 땅 사이에는 술이 없다', () => {
    expect(paint(['pT'], legend, EAST).floor).toEqual({ '0,0': ['tile/path', 'fringe/grass/right'], '1,0': ['tile/tree'] });
    expect(paint(['.fH'], legend, EAST).floor).toMatchObject({ '0,0': ['tile/grass'], '2,0': ['prop/house_front#1'] });
  });

  it('처음 시작하는 땅에는 얹지 않고, 거기서 바깥으로 넘어온 것은 얹는다', () => {
    expect(paint(['.p'], legend).floor).toEqual({ '0,0': ['tile/grass'], '1,0': ['tile/path'] });
    const { floor } = paint(['pp', '.p'], legend, { left: 255, top: 0 });
    expect(floor).toEqual({ '0,0': ['tile/path'], '1,0': ['tile/path'], '0,1': ['tile/grass'], '1,1': ['tile/path', 'fringe/grass/left'] });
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
