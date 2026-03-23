import tileData from '@shared/data/tiles.json' with { type: 'json' };
import type { NpcKind } from './npcs';

/** 타일 한 가지. 저마다의 그림 이름은 `client/art/README.md`에 있다. */
export interface Tile {
  id: number;
  name: string;
  walkable: boolean;
  /** 지도와 대용 그림에 쓰는 색. */
  color: string;
  /** 풀이 없는 맨땅. */
  barren?: boolean;
  /** 옆 칸이 맨땅이면 제 바닥 대신 그 바닥에 놓는다. */
  on_barren?: boolean;
  /** 지붕, 용마름, 앞면으로 나눠 그린다. */
  building?: boolean;
  /** 긴 쪽으로 건너는 널다리. */
  bridge?: boolean;
  /** 아래가 뚫린 곳. 위쪽 가장자리에는 딛고 선 땅의 두께가 보인다. */
  hole?: boolean;
  /** 길 양옆에 하나씩 마주 서는 것. */
  pair?: boolean;
  /** 말을 걸 수 있는 사람. */
  npc?: NpcKind;
  /** 제 바닥 그림이 없는 것의 바닥. 다른 타일의 이름이거나, 옆 칸의 걷는 땅을 따르는 `near`다. */
  ground?: string;
  /** 제 그림에 같이 그려진 바닥. */
  soil?: string;
  /** 맞닿은 땅 가운데 이 값이 큰 쪽이 작은 쪽 위로 넘어온다. 땅이 아닌 것에는 없다. */
  edge?: number;
}

export const TILES = tileData.tiles as unknown as readonly Tile[];

const BY_NAME = new Map(TILES.map((tile) => [tile.name, tile]));

export function tileNamed(name: string): Tile {
  const tile = BY_NAME.get(name);
  if (!tile) throw new Error(`없는 타일입니다: ${name}`);
  return tile;
}
