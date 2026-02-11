import { describe, expect, it } from 'vitest';
import { Npcs } from './npcs';

const TILES: Record<string, string> = { '121,118': 'shop_npc', '135,118': 'smith_npc' };
const npcs = new Npcs({ tileName: (x, y) => TILES[`${x},${y}`] ?? 'grass' });

describe('Npcs', () => {
  it('세 칸 안에 있는 가장 가까운 사람에게 말을 건다', () => {
    expect(npcs.near(121, 121)?.kind).toBe('shop');
    expect(npcs.near(121, 122)).toBeNull();
    expect(npcs.near(134, 119)?.kind).toBe('smith');
  });

  it('그림이 칸 위로 솟은 만큼 머리를 눌러도 된다', () => {
    expect(npcs.at(121.5, 118.9)?.kind).toBe('shop');
    expect(npcs.at(121.5, 117.3)?.kind).toBe('shop');
    expect(npcs.at(121.5, 117.2)).toBeNull();
    expect(npcs.at(122.3, 118.5)).toBeNull();
  });
});
