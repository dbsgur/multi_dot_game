import { MAP_SIZE, type WorldMap } from './map';

export type NpcKind = 'shop' | 'smith';

export interface Npc {
  kind: NpcKind;
  name: string;
  x: number;
  y: number;
}

const KINDS: Readonly<Record<string, Pick<Npc, 'kind' | 'name'>>> = {
  shop_npc: { kind: 'shop', name: '상점' },
  smith_npc: { kind: 'smith', name: '대장간' },
};

/** F로 말을 걸 수 있는 거리. */
const TALK_TILES = 3;
/** 그림은 칸보다 크다. 가로 24픽셀, 세로 28픽셀. */
const HALF_WIDTH = 0.75;
const HEIGHT = 1.75;

/** 마을에서 말을 걸 수 있는 사람들. 자리는 맵에서 읽는다. */
export class Npcs {
  readonly all: readonly Npc[];

  constructor(map: Pick<WorldMap, 'tileName'>) {
    const all: Npc[] = [];
    for (let y = 0; y < MAP_SIZE; y++) {
      for (let x = 0; x < MAP_SIZE; x++) {
        const kind = KINDS[map.tileName(x, y) ?? ''];
        if (kind) all.push({ ...kind, x, y });
      }
    }
    this.all = all;
  }

  /** 가장 가까운 사람. 말을 걸 만큼 가깝지 않으면 null. */
  near(x: number, y: number): Npc | null {
    let best: Npc | null = null;
    let shortest = TALK_TILES + 1;
    for (const npc of this.all) {
      const far = Math.max(Math.abs(npc.x - x), Math.abs(npc.y - y));
      if (far >= shortest) continue;
      best = npc;
      shortest = far;
    }
    return best;
  }

  /** 맵 위의 점에 그려진 사람. `x`, `y`는 소수까지 센 칸 좌표다. */
  at(x: number, y: number): Npc | null {
    return (
      this.all.find(
        (npc) =>
          Math.abs(npc.x + 0.5 - x) <= HALF_WIDTH && y <= npc.y + 1 && y >= npc.y + 1 - HEIGHT,
      ) ?? null
    );
  }
}
