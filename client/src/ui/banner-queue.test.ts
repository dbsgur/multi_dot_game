import { describe, expect, it } from 'vitest';
import { BannerQueue, type News } from './banner-queue';

const level = (n: number): News => ({ tone: 'levelup', title: `레벨 ${n}`, details: [] });
const zone: News = { tone: 'zone', title: '초급 사냥터', details: [] };

describe('BannerQueue', () => {
  it('뜰 것이 없으면 비어 있고, 오면 바로 정해진 시간만큼 뜬다', () => {
    const queue = new BannerQueue();
    expect(queue.current(1000)).toBeNull();
    queue.add(zone, 1000);
    expect(queue.current(1000)).toBe(zone);
    expect(queue.current(4199)).toBe(zone);
    expect(queue.current(4200)).toBeNull();
  });

  it('겹치면 앞 배너를 덮지 않고 온 차례대로 이어서 뜬다', () => {
    const queue = new BannerQueue();
    const [first, second, third] = [level(2), level(3), level(4)];
    for (const news of [first, second, third]) queue.add(news, 1000);
    const shown = [1000, 4100, 4200, 7300, 7400, 10_600].map((now) => queue.current(now));
    expect(shown).toEqual([first, first, second, second, third, null]);
  });

  it('새 스킬이 열린 레벨업은 6초 뜨고, 그 뒤에 다음 배너가 이어서 뜬다', () => {
    const queue = new BannerQueue();
    const [first, learned, last] = [level(9), { ...level(10), tone: 'learned' } as const, level(11)];
    for (const news of [first, learned, last]) queue.add(news, 1000);
    const shown = [1000, 4100, 4200, 10_100, 10_200, 13_300, 13_400].map((now) => queue.current(now));
    expect(shown).toEqual([first, first, learned, learned, last, last, null]);
  });

  it('너무 밀린 소식은 버리고 그다음 것을 보여 준다', () => {
    const queue = new BannerQueue();
    for (let n = 1; n <= 9; n++) queue.add(level(n), 1000);
    const seen = new Set<string>();
    for (let now = 1000; now < 60_000; now += 200) {
      const news = queue.current(now);
      if (news) seen.add(news.title);
    }
    expect([...seen]).toEqual(['레벨 1', '레벨 2', '레벨 3', '레벨 4', '레벨 5']);
  });

  it('구역 이름은 금방 낡으므로 다른 것보다 먼저 버린다', () => {
    const queue = new BannerQueue();
    const [first, second, late] = [level(2), level(3), level(4)];
    for (const news of [first, second, zone, late]) queue.add(news, 1000);
    expect([1000, 4200, 7400].map((now) => queue.current(now))).toEqual([first, second, late]);
  });

  it('탭이 뒤에 있는 동안 온 소식은 돌아왔을 때 아직 새것이면 뜬다', () => {
    const queue = new BannerQueue();
    const [old, fresh] = [level(2), level(3)];
    queue.add(old, 1000);
    queue.add(fresh, 50_000);
    expect(queue.current(60_000)).toBe(fresh);
  });
});
