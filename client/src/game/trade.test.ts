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
  const picks = (items: ItemStack[], level = 30, reborn = false) =>
    plainOnes(items, level, reborn).plain.map(({ item }) => item);
  const left = (items: ItemStack[], level = 30, reborn = false) =>
    plainOnes(items, level, reborn).kept.map(({ item }) => item);
  const worn = (item: number, slot: number, plus = 0): ItemStack => ({ uid: 90 + slot, item, plus, slot });

  it('일반 등급을 모두 골라도 강화한 것과 낀 것은 빠진다', () => {
    const items = [...bag([1], [1, 2], [2], [61]), worn(55, Slot.Armor)];
    expect(picks(items)).toEqual([1]);
    expect(left(items)).toEqual([]);
  });

  it('낀 것보다 좋은 같은 종류의 무기와 갑옷은 고르지 않는다', () => {
    const [wood, bronze, twin, cotton, leather] = [7, 9, 15, 55, 57];
    const loot = bag([bronze], [leather], [twin], [wood], [cotton]);
    const items = [...loot, worn(wood, Slot.Main, 3), worn(cotton, Slot.Armor)];
    expect(picks(items)).toEqual([twin, wood, cotton]);
    expect(left(items)).toEqual([bronze, leather]);
    // 예비로 낀 것과도 견준다.
    expect(left([...items, worn(13, Slot.Spare)])).toEqual([bronze, leather, twin]);
    // 바꿔 낀 뒤에 남은 같은 것은 골라도 된다.
    expect(picks([...bag([bronze], [leather]), worn(bronze, Slot.Main), worn(leather, Slot.Armor)])).toEqual([
      bronze, leather,
    ]);
  });

  it('강화한 만큼 셈해 견주고, 갑옷을 입지 않았으면 갑옷은 모두 남긴다', () => {
    const [wood, bronze, cotton] = [7, 9, 55];
    expect(left([...bag([bronze]), worn(wood, Slot.Main, 9)])).toEqual([bronze]);
    expect(picks([...bag([bronze]), worn(wood, Slot.Main, 10)])).toEqual([bronze]);
    expect(left([...bag([cotton]), worn(wood, Slot.Main)])).toEqual([cotton]);
  });

  it('환생한 사람에게는 아직 못 끼는 장비를 부위와 종류에 상관없이 골라 주지 않는다', () => {
    const [wood, bronze, bow, fur] = [7, 9, 39, 59];
    const items = [...bag([bronze], [bow], [fur], [wood]), worn(wood, Slot.Main, 10), worn(57, Slot.Armor)];
    expect(picks(items, 5, true)).toEqual([wood]);
    expect(left(items, 5, true)).toEqual([bronze, bow, fur]);
    // 레벨이 되면 지금까지와 같다.
    expect(left(items, 11, true)).toEqual([fur]);
    expect(picks(items, 5, false)).toEqual([bronze, bow, wood]);
  });

  it('값은 고른 것의 판매가를 더한 것이다', () => {
    expect(saleTotal(bag([1], [2], [55]))).toBe(20 + 60 + 20);
  });
});
