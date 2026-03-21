import { Npcs } from './npcs';
import { TILES, type Tile } from './tiles';

export const MAP_SIZE = 256;

const TILE_OF = new Map(TILES.map((tile) => [tile.id, tile]));

export class WorldMap {
  /** 서버가 알려 주는 해시와 비교하는 FNV-1a 32비트 값. */
  readonly hash: number;
  readonly npcs: Npcs;

  /** `cells`는 칸마다의 타일 번호. 윗줄부터 차례로 있다. */
  constructor(readonly cells: Uint8Array) {
    if (cells.length !== MAP_SIZE * MAP_SIZE) throw new Error(`map size: ${cells.length}`);
    this.hash = fnv1a(cells);
    this.npcs = new Npcs(this);
  }

  tile(x: number, y: number): Tile | null {
    if (!inside(x, y)) return null;
    return TILE_OF.get(this.cells[y * MAP_SIZE + x]!) ?? null;
  }

  isWalkable(x: number, y: number): boolean {
    return this.tile(x, y)?.walkable === true;
  }

  /** 이 타일이 놓인 칸 모두. */
  spotsOf({ id }: Tile): { x: number; y: number }[] {
    const spots = [];
    for (let i = this.cells.indexOf(id); i >= 0; i = this.cells.indexOf(id, i + 1)) {
      spots.push({ x: i % MAP_SIZE, y: Math.floor(i / MAP_SIZE) });
    }
    return spots;
  }
}

function inside(x: number, y: number): boolean {
  return x >= 0 && y >= 0 && x < MAP_SIZE && y < MAP_SIZE;
}

export function fnv1a(bytes: Uint8Array): number {
  let hash = 0x811c9dc5;
  for (const byte of bytes) hash = Math.imul(hash ^ byte, 0x01000193);
  return hash >>> 0;
}

export async function loadMap(url: string): Promise<WorldMap> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`map: ${response.status}`);
  return new WorldMap(new Uint8Array(await response.arrayBuffer()));
}
