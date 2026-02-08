import { describe, expect, it } from 'vitest';
import { directionTo } from './direction';

describe('방향', () => {
  it.each([
    [10, 0, '동쪽'], [0, 10, '남쪽'], [-10, 1, '서쪽'], [0, -10, '북쪽'], [10, 9, '남동쪽'], [-8, -10, '북서쪽'],
  ])('(%i, %i)은 %s', (x, y, name) => {
    expect(directionTo({ x: 0, y: 0 }, { x, y })).toBe(name);
  });
});
