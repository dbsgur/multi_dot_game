import { describe, expect, it } from 'vitest';
import { Slot } from '../net/protocol';
import { SHOP } from './data';
import { stats } from './testing';
import { mostBuyable, plainOnes, saleTotal, whyNotBuy, whyShort } from './trade';
import type { ItemStack } from './world';

const potion = SHOP.entries.find(({ type }) => type === 'hp_potion')!;
const robe = SHOP.entries.find(({ item }) => item === 55)!;
const bag = (...items: [item: number, plus?: number][]): ItemStack[] =>
  items.map(([item, plus = 0], i) => ({ uid: i + 1, item, plus, slot: Slot.Bag }));

describe('사기', () => {
  it('모자란 골드를 알려 준다', () => {
    const poor = stats({ gold: robe.price - 12 });
    expect(whyNotBuy(robe, 1, poor, [])).toBe('12골드가 모자랍니다.');
    expect(whyNotBuy(robe, 1, stats({ gold: robe.price }), [])).toBeNull();
    expect(whyShort(1500, stats({ gold: 0 }))).toBe('1,500골드가 모자랍니다.');
  });

  it('가방이 가득 차면 장비는 못 사고 물약은 산다', () => {
    const full = bag(...Array.from({ length: 30 }, (): [number] => [55]));
    const rich = stats({ gold: 10_000 });
    expect(whyNotBuy(robe, 1, rich, full)).toMatch(/가득/);
    expect(mostBuyable(robe, rich, full)).toBe(0);
    expect(whyNotBuy(potion, 5, rich, full)).toBeNull();
  });

  it('물약은 골드와 99개 가운데 먼저 닿는 데까지 산다', () => {
    expect(mostBuyable(potion, stats({ gold: potion.price * 7 + 1 }), [])).toBe(7);
    expect(mostBuyable(potion, stats({ gold: 100_000, hp_potion: 90 }), [])).toBe(9);
    expect(whyNotBuy(potion, 10, stats({ gold: 100_000, hp_potion: 90 }), [])).toMatch(/99개/);
  });
});

describe('팔기', () => {
  it('일반 등급을 모두 골라도 강화한 것과 낀 것은 빠진다', () => {
    const items = bag([1], [1, 2], [2], [61]);
    items.push({ uid: 9, item: 55, plus: 0, slot: Slot.Armor });
    expect(plainOnes(items).map(({ uid }) => uid)).toEqual([1]);
  });

  it('값은 고른 것의 판매가를 더한 것이다', () => {
    expect(saleTotal(bag([1], [2], [55]))).toBe(20 + 60 + 20);
  });
});
