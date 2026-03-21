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
  /** 말을 걸 수 있는 사람. */
  npc?: NpcKind;
  /** 제 바닥 그림이 없는 것의 바닥. 다른 타일의 이름이다. */
  ground?: string;
}

export const TILES = tileData.tiles as unknown as readonly Tile[];
