import { describe, expect, it } from 'vitest';
import { SHOP } from './data';
import { EDGE_COLORS, HALO_STEPS, glowCss, glowOf, nextGlowText } from './gear-glow';

/** 테두리의 색과 오라의 단계, 색. */
const lookOf = (plus: number) => {
  const glow = glowOf(plus);
  return glow && [glow.edge, glow.halo?.step ?? 0, glow.halo?.color ?? null];
};

describe('강화 수치로 정해지는 빛', () => {
  it('강화하지 않은 장비는 빛나지 않는다', () => {
    expect(glowOf(0)).toBeNull();
  });

  it('+10까지는 한 번 강화할 때마다 테두리의 색이 바뀐다', () => {
    const edges = Array.from({ length: 10 }, (_, i) => glowOf(i + 1)!.edge);
    expect(edges).toEqual([...EDGE_COLORS]);
    expect(new Set(edges).size).toBe(10);
    expect(edges.every((_, i) => glowOf(i + 1)!.halo === null)).toBe(true);
  });

  it.each([
    [11, ['rainbow', 0, null]],
    [99, ['rainbow', 0, null]],
    [100, ['rainbow', 1, 'gray']],
    [199, ['rainbow', 1, 'gray']],
    [200, ['rainbow', 2, 'green']],
    [700, ['rainbow', 7, 'gold']],
    [800, ['rainbow', 8, 'rainbow']],
    [900, ['rainbow', 9, 'black']],
    [998, ['rainbow', 9, 'black']],
    [999, ['rainbow', 10, 'black']],
  ])('+%i이면 %j', (plus, look) => {
    expect(lookOf(plus)).toEqual(look);
  });

  it('오라는 +100부터 백마다, 그리고 강화의 끝에서 한 단계씩 오른다', () => {
    expect(HALO_STEPS).toEqual([100, 200, 300, 400, 500, 600, 700, 800, 900, 999]);
    expect(HALO_STEPS.at(-1)).toBe(SHOP.enhance.max);
    const halos = HALO_STEPS.map((plus) => glowOf(plus)!.halo!);
    expect(halos.map(({ step }) => step)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    // 단계가 오르면 줄어드는 것이 없고, 끝은 그 앞보다 뚜렷하게 크다.
    halos.slice(1).forEach((halo, i) => {
      expect(halo.sparks).toBeGreaterThan(halos[i]!.sparks);
      expect(halo.reach).toBeGreaterThanOrEqual(halos[i]!.reach);
    });
    expect(halos[9]!.reach).toBeGreaterThan(halos[8]!.reach);
  });

  it('더 강화하면 겉모습이 언제 달라지는지 알려 준다', () => {
    expect(nextGlowText(0)).toBe('성공하면 테두리의 색이 바뀝니다.');
    expect(nextGlowText(9)).toBe('성공하면 테두리의 색이 바뀝니다.');
    expect(nextGlowText(10)).toBe('+100에 오라가 생깁니다.');
    expect(nextGlowText(99)).toBe('+100에 오라가 생깁니다.');
    expect(nextGlowText(100)).toBe('+200에 오라가 한 단계 오릅니다.');
    expect(nextGlowText(900)).toBe('+999에 오라가 한 단계 오릅니다.');
    expect(nextGlowText(999)).toBeNull();
  });

  it('칸에 칠할 색은 그림의 색과 같고, 무지개는 따로 칠한다', () => {
    expect(glowCss('teal')).toBe('#3fd8c4');
    expect(glowCss('gray')).toBe('#dde4f0');
    expect(glowCss('black')).toBe('#0d0718');
    expect(glowCss('rainbow')).toBeNull();
  });
});
