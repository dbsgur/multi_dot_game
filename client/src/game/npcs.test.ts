import { describe, expect, it } from 'vitest';
import { MAP, WorldMap, cellOf } from './map';
import type { NpcKind } from './npcs';
import { TILES } from './tiles';

/** 이 사람들이 선 맵. 나머지는 풀밭이다. */
function npcsAt(...spots: [npc: NpcKind, x: number, y: number][]) {
  const cells = new Uint8Array(MAP.width * MAP.height);
  for (const [kind, x, y] of spots) cells[cellOf(x, y)] = TILES.find(({ npc }) => npc === kind)!.id;
  return new WorldMap(cells).npcs;
}

describe('Npcs', () => {
  const npcs = npcsAt(['shop', 121, 118], ['smith', 135, 118]);

  it('맵에서 자리와 이름을 읽는다', () => {
    expect(npcs.all).toEqual([
      { kind: 'shop', name: '상점', x: 121, y: 118 },
      { kind: 'smith', name: '대장간', x: 135, y: 118 },
    ]);
  });

  it('세 칸 안에 있는 가장 가까운 사람에게 말을 건다', () => {
    expect(npcs.near(121, 121)?.kind).toBe('shop');
    expect(npcs.near(121, 122)).toBeNull();
    expect(npcs.near(134, 119)?.kind).toBe('smith');
  });

  it('같은 일을 하는 사람이 여럿이면 가까운 쪽에게 말을 건다', () => {
    const many = npcsAt(['shop', 0, 0], ['shop', 5, 0], ['smith', 8, 0], ['shop', 255, 255]);
    expect(many.all).toHaveLength(4);
    expect(many.near(2, 1)).toMatchObject({ kind: 'shop', x: 0 });
    expect(many.near(3, 1)).toMatchObject({ kind: 'shop', x: 5 });
    expect(many.near(7, 1)).toMatchObject({ kind: 'smith', x: 8 });
    expect(many.near(254, 253)).toMatchObject({ kind: 'shop', x: 255, y: 255 });
    expect(many.at(255.5, 255.5)).toMatchObject({ x: 255, y: 255 });
  });

  it('그림이 칸 위로 솟은 만큼 머리를 눌러도 된다', () => {
    expect(npcs.at(121.5, 118.9)?.kind).toBe('shop');
    expect(npcs.at(121.5, 117.3)?.kind).toBe('shop');
    expect(npcs.at(121.5, 117.2)).toBeNull();
    expect(npcs.at(122.3, 118.5)).toBeNull();
  });
});
