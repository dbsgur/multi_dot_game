import { describe, expect, it } from 'vitest';
import { ZONES } from '../game/zones';
import { WHITE, blend, multiply } from './tint';
import { ZoneLight } from './zone-light';

const west = ZONES.find(({ key }) => key === 'west_1')!;
const tint = Number.parseInt(west.tint!.slice(1), 16);
/** 왼쪽 문의 안과 밖. */
const inside = { x: 0, y: 135 };
const outside = { x: -1, y: 135 };

describe('구역의 빛', () => {
  it('걸어서 넘으면 1초에 걸쳐 바뀌고, 도중에 돌아서면 거기서부터 돌아간다', () => {
    const light = new ZoneLight();
    expect(light.shine(inside, false, 0)).toBe(WHITE);
    expect(light.shine(outside, false, 1000)).toBe(WHITE);
    const half = light.shine(outside, false, 1500);
    expect(half).toBe(blend(WHITE, tint, 0.5));
    expect(light.shine(inside, false, 1500)).toBe(half);
    expect(light.shine(inside, false, 2500)).toBe(WHITE);
    light.shine(outside, false, 3000);
    expect(light.shine(outside, false, 4000)).toBe(tint);
  });

  it('순간이동하거나 움직임을 줄였으면 바로 바뀐다', () => {
    const light = new ZoneLight();
    expect(light.shine(outside, false, 0)).toBe(tint);
    expect(light.shine({ x: 128, y: 128 }, false, 16)).toBe(WHITE);
    light.shine(inside, false, 32);
    expect(light.shine(outside, true, 48)).toBe(tint);
  });

  it('필살기로 어두운 땅에는 두 빛을 곱한다', () => {
    expect(multiply(tint, WHITE)).toBe(tint);
    expect(multiply(0x804020, 0xff8000)).toBe(0x802000);
  });
});
