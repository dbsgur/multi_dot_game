import { expect, it } from 'vitest';
import { TILES } from './tiles';

it('타일마다 지도에 칠할 색이 있고, 번호와 이름이 겹치지 않는다', () => {
  for (const { color } of TILES) expect(color).toMatch(/^#[0-9a-f]{6}$/);
  expect(new Set(TILES.map(({ id }) => id)).size).toBe(TILES.length);
  expect(new Set(TILES.map(({ name }) => name)).size).toBe(TILES.length);
});

it('선 것의 바닥은 제 그림이 있는 다른 타일이다', () => {
  const grounds = TILES.flatMap(({ ground }) => ground ?? []);
  for (const ground of grounds) expect(TILES.find(({ name }) => name === ground)).not.toHaveProperty('ground');
});
