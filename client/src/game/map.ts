import { Npcs } from './npcs';
import { TILES, type Tile } from './tiles';

/** 맵의 왼쪽 위 칸과 가로, 세로 칸 수. */
export const MAP = { left: -448, top: -352, width: 1152, height: 960 };

const TILE_OF = new Map(TILES.map((tile) => [tile.id, tile]));

export class WorldMap {
  /** 서버가 알려 주는 해시와 비교하는 FNV-1a 32비트 값. */
  readonly hash: number;
  readonly npcs: Npcs;

  /** `cells`는 칸마다의 타일 번호. 윗줄부터 차례로 있다. */
  constructor(readonly cells: Uint8Array) {
    if (cells.length !== MAP.width * MAP.height) throw new Error(`map size: ${cells.length}`);
    this.hash = fnv1a(cells);
    this.npcs = new Npcs(this);
  }

  tile(x: number, y: number): Tile | null {
    if (!inside(x, y)) return null;
    return TILE_OF.get(this.cells[cellOf(x, y)]!) ?? null;
  }

  isWalkable(x: number, y: number): boolean {
    return this.tile(x, y)?.walkable === true;
  }

  /** 이 타일이 놓인 칸 모두. */
  spotsOf({ id }: Tile): { x: number; y: number }[] {
    const spots = [];
    for (let i = this.cells.indexOf(id); i >= 0; i = this.cells.indexOf(id, i + 1)) {
      spots.push({ x: MAP.left + (i % MAP.width), y: MAP.top + Math.floor(i / MAP.width) });
    }
    return spots;
  }
}

/** `cells`에서 몇 번째 칸인지. */
export function cellOf(x: number, y: number): number {
  return (y - MAP.top) * MAP.width + x - MAP.left;
}

function inside(x: number, y: number): boolean {
  const [column, row] = [x - MAP.left, y - MAP.top];
  return column >= 0 && row >= 0 && column < MAP.width && row < MAP.height;
}

export function fnv1a(bytes: Uint8Array): number {
  let hash = 0x811c9dc5;
  for (const byte of bytes) hash = Math.imul(hash ^ byte, 0x01000193);
  return hash >>> 0;
}

export async function loadMap(url: string): Promise<WorldMap> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`map: ${response.status}`);
  return new WorldMap(await unpack(new Uint8Array(await response.arrayBuffer())));
}

/** 배포한 파일은 gzip으로 눌려 있다. 개발 서버의 것과 웹 서버가 풀어서 보낸 것은 그대로 쓴다. */
async function unpack(bytes: Uint8Array<ArrayBuffer>): Promise<Uint8Array> {
  if (bytes[0] !== 0x1f || bytes[1] !== 0x8b) return bytes;
  const unpacked = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
  return new Uint8Array(await new Response(unpacked).arrayBuffer());
}
