import tileData from '@shared/data/tiles.json' with { type: 'json' };

export const MAP_SIZE = 256;

const TILES = new Map(tileData.tiles.map((tile) => [tile.id, tile]));

export class WorldMap {
  /** 서버가 알려 주는 해시와 비교하는 FNV-1a 32비트 값. */
  readonly hash: number;

  constructor(private readonly cells: Uint8Array) {
    if (cells.length !== MAP_SIZE * MAP_SIZE) throw new Error(`map size: ${cells.length}`);
    this.hash = fnv1a(cells);
  }

  tileName(x: number, y: number): string | null {
    if (!inside(x, y)) return null;
    return TILES.get(this.cells[y * MAP_SIZE + x]!)?.name ?? null;
  }

  isWalkable(x: number, y: number): boolean {
    return inside(x, y) && TILES.get(this.cells[y * MAP_SIZE + x]!)?.walkable === true;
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
