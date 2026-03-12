import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { ServerMsg } from '../net/protocol';
import { type AuraStrip, auraName } from '../render/sheet';
import { AURA_COLORS, auraOf } from './aura';
import { STEP_MS } from './motion';
import { ME, Weapon, boons, receive, visitor, worldWith } from './testing';
import type { Player } from './world';

/** 단계, 테두리, 불꽃, 크기. */
const lookOf = (rebirths: number) => {
  const aura = auraOf(rebirths);
  return aura && [aura.step, aura.outline, aura.flame, aura.size];
};

describe('환생한 횟수로 정해지는 오라', () => {
  it.each([
    [0, null],
    [4, null],
    [5, [1, 'gray', null, 1]],
    [9, [1, 'gray', null, 1]],
    [10, [2, 'green', null, 1]],
    [34, [6, 'red', null, 1]],
    [35, [7, 'gold', null, 1]],
    [39, [7, 'gold', null, 1]],
    [40, [8, 'gold', 'gray', 1]],
    [44, [8, 'gold', 'gray', 1]],
    [45, [9, 'gold', 'green', 1]],
    [69, [13, 'gold', 'red', 1]],
    [70, [14, 'gold', 'gold', 1]],
    [99, [14, 'gold', 'gold', 1]],
    [100, [15, 'rainbow', 'rainbow', 1]],
    [199, [15, 'rainbow', 'rainbow', 1]],
    [200, [16, 'gold', 'black', 1]],
    [299, [16, 'gold', 'black', 1]],
    [300, [16, 'gold', 'black', 1.25]],
    [500, [16, 'gold', 'black', 1.75]],
    [999, [16, 'gold', 'black', 2.75]],
    [1000, [16, 'gold', 'black', 3]],
    [65_535, [16, 'gold', 'black', 3]],
  ])('%i번', (rebirths, look) => {
    expect(lookOf(rebirths)).toEqual(look);
  });

  it('다섯 번마다 테두리 일곱 색, 그다음 오라 일곱 색이 같은 차례로 온다', () => {
    const steps = AURA_COLORS.map((_, i) => (i + 1) * 5);
    expect(steps.map((n) => auraOf(n)!.outline)).toEqual(AURA_COLORS);
    expect(steps.map((n) => auraOf(n + 35)!.flame)).toEqual(AURA_COLORS);
  });

  it('환생을 더 할수록 단계와 크기가 줄지 않는다', () => {
    const ranks = Array.from({ length: 1200 }, (_, n) => (auraOf(n)?.step ?? 0) + (auraOf(n)?.size ?? 1));
    expect(ranks).toEqual(ranks.toSorted((a, b) => a - b));
  });

  it('어느 횟수의 오라든 그림이 있다', () => {
    const { auras } = JSON.parse(readFileSync('public/art/atlas.json', 'utf8')) as { auras: Record<string, AuraStrip> };
    const names = Array.from({ length: 1001 }, (_, n) => auraOf(n)).flatMap((aura) => (aura && auraName(aura)) ?? []);
    expect(new Set(names)).toEqual(new Set(Object.keys(auras)));
  });
});

describe('누구의 오라인지', () => {
  const reborn = (id: number, rebirths: number): ServerMsg => ({ type: 'Reborn', id, rebirths, step_ms: STEP_MS });

  it('나는 접속할 때 온 은혜로 알고, 환생하는 순간 바뀐다', () => {
    const world = worldWith(Weapon.Katana, boons({ speed: 2, powers: [30, 7, 0, 0, 0, 0, 0, 0, 0] }));
    expect(lookOf(world.self!.rebirths)).toEqual([7, 'gold', null, 1]);
    receive(world, 1100, reborn(ME, 40));
    expect(lookOf(world.self!.rebirths)).toEqual([8, 'gold', 'gray', 1]);
  });

  it('남은 보이기 시작할 때부터 알고, 환생하는 순간 바뀐다', () => {
    const world = worldWith(Weapon.Katana, { ...visitor(3), rebirths: 199 } as ServerMsg);
    const player = world.entities.get(3) as Player;
    expect(lookOf(player.rebirths)).toEqual([15, 'rainbow', 'rainbow', 1]);
    receive(world, 1100, reborn(3, 200));
    expect(lookOf(player.rebirths)).toEqual([16, 'gold', 'black', 1]);
  });
});
