import { describe, expect, it } from 'vitest';
import { SHAKE_MS, type Stir, duskOf, shakeOf } from './stir';

const stir = (change: Partial<Stir> = {}): Stir => ({
  start: 1000, end: 2000, shakeAt: 1100, shakePx: 4, ...change,
});
const TIMES = Array.from({ length: 1400 }, (_, i) => 900 + i);

describe('필살기가 화면 전체에 주는 것', () => {
  it('땅은 한 번 어두워졌다가 돌아올 뿐 깜빡이지 않는다', () => {
    const dusks = TIMES.map((now) => duskOf([stir()], now));
    expect([dusks[0], Math.max(...dusks), dusks.at(-1)]).toEqual([0, 1, 0]);
    const darkest = dusks.indexOf(1);
    const lastDark = dusks.lastIndexOf(1);
    expect(dusks.slice(0, darkest).every((dusk, i, all) => i === 0 || dusk >= all[i - 1]!)).toBe(true);
    expect(dusks.slice(lastDark).every((dusk, i, all) => i === 0 || dusk <= all[i - 1]!)).toBe(true);
  });

  it('둘이 겹치면 더 어두운 쪽을 따라 도중에 밝아지지 않는다', () => {
    const two = [stir(), stir({ start: 1600, end: 2600 })];
    for (let now = 1200; now <= 2200; now += 10) expect(duskOf(two, now)).toBeGreaterThan(0.6);
  });

  it('흔들림은 정해진 폭을 넘지 않고 정수만큼만 움직이다가 끝난다', () => {
    const shakes = TIMES.map((now) => shakeOf([stir()], now));
    expect(shakes.every(({ x, y }) => Number.isInteger(x) && Number.isInteger(y))).toBe(true);
    const farthest = Math.max(...shakes.flatMap(({ x, y }) => [Math.abs(x), Math.abs(y)]));
    expect(farthest).toBeGreaterThan(1);
    expect(farthest).toBeLessThanOrEqual(4);
    expect(shakeOf([stir()], 1099)).toEqual({ x: 0, y: 0 });
    expect(shakeOf([stir()], 1100 + SHAKE_MS)).toEqual({ x: 0, y: 0 });
  });

  it('겹치면 더하지 않고 더 센 쪽만 따른다', () => {
    const two = [stir(), stir({ shakePx: 2 })];
    for (const now of TIMES) expect(shakeOf(two, now)).toEqual(shakeOf([stir()], now));
  });
});
