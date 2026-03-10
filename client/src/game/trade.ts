import { BAG, ITEMS, type Item, SHOP } from './data';
import { bagOf, isBagFull, isBetter, isPrecious, itemOf } from './gear';
import type { ItemStack, Stats } from './world';

export type ShopEntry = (typeof SHOP.entries)[number];

/** 물약이면 null. */
export function itemFor(entry: ShopEntry): Item | null {
  return entry.item === undefined ? null : (ITEMS.get(entry.item) ?? null);
}

export function potionsHeld({ type }: ShopEntry, stats: Stats): number {
  return type === 'hp_potion' ? stats.hp_potion : stats.mp_potion;
}

/** 지금 한 번에 살 수 있는 가장 많은 수. 장비는 하나씩 산다. */
export function mostBuyable(entry: ShopEntry, stats: Stats, items: readonly ItemStack[]): number {
  const affordable = Math.floor(stats.gold / entry.price);
  if (itemFor(entry)) return isBagFull(items) ? 0 : Math.min(1, affordable);
  return Math.min(affordable, SHOP.potion.max - potionsHeld(entry, stats));
}

/** 살 수 없는 이유. 살 수 있으면 null. */
export function whyNotBuy(
  entry: ShopEntry,
  count: number,
  stats: Stats,
  items: readonly ItemStack[],
): string | null {
  if (itemFor(entry) && isBagFull(items)) return `가방 ${BAG.size}칸이 가득 찼습니다.`;
  if (!itemFor(entry) && potionsHeld(entry, stats) + count > SHOP.potion.max) {
    return `${SHOP.potion.max}개까지 가질 수 있습니다. 지금 ${potionsHeld(entry, stats)}개입니다.`;
  }
  return whyShort(entry.price * count, stats);
}

/** 골드가 모자라면 얼마나 모자란지. */
export function whyShort(cost: number, { gold }: Stats): string | null {
  return gold < cost ? `${goldText(cost - gold)}가 모자랍니다.` : null;
}

export function goldText(amount: number): string {
  return `${amount.toLocaleString('ko-KR')}골드`;
}

export function saleTotal(stacks: readonly ItemStack[]): number {
  return stacks.reduce((sum, stack) => sum + (itemOf(stack)?.sell_price ?? 0), 0);
}

/** 강화하지 않은 일반 등급. 팔아도 아깝지 않은 `plain`과, 골라 주지 않는 `kept`로 나눈다. */
export function plainOnes(
  items: readonly ItemStack[],
  level: number,
  reborn: boolean,
): Record<'plain' | 'kept', readonly ItemStack[]> {
  const common = bagOf(items).filter((stack) => itemOf(stack)?.grade === 0 && !isPrecious(stack));
  // 환생하면 쓰던 장비가 모두 가방에 있다. 레벨이 되면 다시 낄 것을 한꺼번에 팔아 버리지 않게 한다.
  const isKept = (stack: ItemStack) =>
    isBetter(items, stack) || (reborn && itemOf(stack)!.level > level);
  return {
    plain: common.filter((stack) => !isKept(stack)),
    kept: common.filter(isKept),
  };
}
