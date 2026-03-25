import { describe, expect, it } from 'vitest';
import { stats } from '../game/testing';
import { lowHpText } from './low-hp';

describe('체력 경고', () => {
  const at = (hp: number, hp_potion = 5) => lowHpText(stats({ hp, max_hp: 100, hp_potion }));

  it('30%보다 낮은 동안에만 있고, 쓰러지면 없다', () => {
    expect([30, 29, 1, 0].map((hp) => at(hp) !== null)).toEqual([false, true, true, false]);
  });

  it('남은 물약의 수를 적고, 없으면 안전지대로 가라고 한다', () => {
    expect(at(20, 5)).toBe('체력이 낮습니다. `E` 물약 5개');
    expect(at(20, 0)).toBe('체력이 낮습니다. 안전 구역에서는 빨리 회복됩니다');
  });
});
