import { expect, it } from 'vitest';
import { TILES, tileNamed } from './tiles';

it('타일마다 지도에 칠할 색이 있고, 번호와 이름이 겹치지 않는다', () => {
  for (const { color } of TILES) expect(color).toMatch(/^#[0-9a-f]{6}$/);
  expect(new Set(TILES.map(({ id }) => id)).size).toBe(TILES.length);
  expect(new Set(TILES.map(({ name }) => name)).size).toBe(TILES.length);
});

it('선 것의 바닥과 같이 그려진 바닥은 술이 넘나드는 땅이다', () => {
  const lands = TILES.flatMap(({ ground, soil }) => [ground, soil]).filter((name) => name && name !== 'near');
  expect(lands.length).toBeGreaterThan(0);
  for (const name of lands) expect(tileNamed(name!)).toHaveProperty('edge');
});

it('걷는 땅은 다리 말고 모두 술이 넘나든다', () => {
  for (const { name, walkable, bridge, edge } of TILES) if (walkable && !bridge) expect(edge, name).toBeTypeOf('number');
});
