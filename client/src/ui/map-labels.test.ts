import { expect, it } from 'vitest';
import { ZONES, zoneAt } from '../game/zones';
import { ZONE_LABELS } from './map-labels';

it.each(ZONES.filter(({ safe }) => !safe))('$name의 글자는 그 구역 안에 놓인다', ({ key }) => {
  const [x, y] = ZONE_LABELS[key]!;
  expect(zoneAt(x, y)?.key).toBe(key);
});
