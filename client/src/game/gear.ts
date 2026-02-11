import weaponData from '@shared/data/weapons.json' with { type: 'json' };
import { Slot } from '../net/protocol';
import { BAG, FOCUS, ITEMS, type Item, SHOP, powerOf, skillsOf, weaponOf } from './data';
import type { ItemStack } from './world';

/** 공격력 1마다 버프와 치유가 세지는 무기. */
const SUPPORT_WEAPONS = new Set(['orb', 'beads']);
const SUPPORT_PER_ATK = weaponData.support_per_atk;
/** `GRADES`의 마지막. */
export const RARE = 2;

/** 데이터에 없는 장비는 버려진 것이라 화면에 보이지 않는다. */
export function itemOf({ item }: Pick<ItemStack, 'item'>): Item | null {
  return ITEMS.get(item) ?? null;
}

/** "무쇠 언월도 +3" */
export function titleOf(stack: Pick<ItemStack, 'item' | 'plus'>): string {
  const name = itemOf(stack)?.name ?? '';
  return stack.plus > 0 ? `${name} +${stack.plus}` : name;
}

/** 낄 수 있는 칸. 무기는 손과 예비 두 곳이다. */
export function slotsFor(item: Item): number[] {
  if (item.slot === 'weapon') return [Slot.Main, Slot.Spare];
  return [item.slot === 'armor' ? Slot.Armor : Slot.Accessory];
}

/** 가방에 든 것. 낀 것은 칸을 차지하지 않는다. */
export function bagOf(items: readonly ItemStack[]): ItemStack[] {
  return items.filter((stack) => stack.slot === Slot.Bag && itemOf(stack));
}

export function isBagFull(items: readonly ItemStack[]): boolean {
  return bagOf(items).length >= BAG.size;
}

/** 견주어 볼, 지금 낀 것. 무기는 같은 종류를 끼고 있으면 그것과, 아니면 손에 든 것과 비교한다. */
export function rivalOf(items: readonly ItemStack[], stack: ItemStack): ItemStack | null {
  const item = itemOf(stack);
  if (!item || stack.slot !== Slot.Bag) return null;
  const worn = slotsFor(item).map((slot) => items.find((other) => other.slot === slot));
  return worn.find((other) => other && itemOf(other)?.weapon === item.weapon) ?? worn[0] ?? null;
}

export interface StatLine {
  label: string;
  value: number;
  /** 낀 것과의 차이. 견줄 것이 아니면 null. */
  diff: number | null;
  unit: '' | '%';
}

const STAT_LABELS = { atk: '공격력', def: '방어력', hp: '체력', mp: '마력' } as const;

/** `focus`는 무기마다 쌓인 전념의 수 9개. */
export function statLines(
  items: readonly ItemStack[],
  stack: ItemStack,
  focus: readonly number[],
): StatLine[] {
  const item = itemOf(stack);
  if (!item) return [];
  const rival = rivalOf(items, stack);
  const rivalItem = rival && itemOf(rival);
  const compares = stack.slot === Slot.Bag;
  const mine = powerOf(item, stack.plus);
  const theirs = rivalItem && powerOf(rivalItem, rival.plus);
  const lines: StatLine[] = [];
  for (const key of ['atk', 'def', 'hp', 'mp'] as const) {
    const before = theirs?.[key] ?? 0;
    if (mine[key] === 0 && before === 0) continue;
    const diff = compares ? mine[key] - before : null;
    lines.push({ label: STAT_LABELS[key], value: mine[key], diff, unit: '' });
  }
  const support = supportOf(item, stack.plus, focus);
  if (support) {
    const before =
      rivalItem?.weapon === item.weapon ? supportOf(rivalItem, rival!.plus, focus)!.percent : null;
    const diff = compares && before !== null ? round1(support.percent - before) : null;
    lines.push({ label: support.name, value: support.percent, diff, unit: '%' });
  }
  return lines;
}

/** 오브와 염주의 첫 스킬이 얼마나 센지. 다른 무기면 null. */
export function supportOf(
  item: Item,
  plus: number,
  focus: readonly number[],
): { name: string; percent: number } | null {
  if (item.weapon === null || !SUPPORT_WEAPONS.has(weaponOf(item.weapon).key)) return null;
  const skill = skillsOf(item.weapon).find(({ order }) => order === 0)!;
  const { atk } = powerOf(item, plus);
  const scale = 1 + FOCUS.power_per_band * (focus[item.weapon - 1] ?? 0) + SUPPORT_PER_ATK * atk;
  return { name: skill.name, percent: round1(skill.effects[0]!.value * scale * 100) };
}

export interface Upgrade {
  cost: number;
  /** 0~1. */
  chance: number;
  /** 성공하면 바뀌는 숫자. */
  changes: { label: string; from: string; to: string }[];
}

/** 한 번 강화하는 데 드는 것과 얻는 것. 더 강화할 수 없으면 null. */
export function upgradeOf({ item: id, plus }: ItemStack, focus: readonly number[]): Upgrade | null {
  const item = ITEMS.get(id);
  const { max, chance, cost_base } = SHOP.enhance;
  if (!item || plus >= max) return null;
  const [now, next] = [powerOf(item, plus), powerOf(item, plus + 1)];
  const changes: Upgrade['changes'] = (['atk', 'def', 'hp', 'mp'] as const)
    .filter((key) => next[key] > 0)
    .map((key) => ({ label: STAT_LABELS[key], from: `${now[key]}`, to: `${next[key]}` }));
  const support = supportOf(item, plus, focus);
  if (support) {
    const { percent } = supportOf(item, plus + 1, focus)!;
    changes.push({ label: support.name, from: percentText(support.percent), to: percentText(percent) });
  }
  return { cost: cost_base[item.tier - 1]! * (plus + 1), chance: chance[plus]!, changes };
}

/** 팔기 전에 한 번 더 물어볼 것. 강화한 것과 희귀는 되돌릴 수 없는 손해가 크다. */
export function isPrecious(stack: ItemStack): boolean {
  return stack.plus > 0 || (itemOf(stack)?.grade ?? 0) >= RARE;
}

export function percentText(percent: number): string {
  return `${percent.toFixed(1)}%`;
}

function round1(value: number): number {
  return Math.round(value * 10) / 10;
}
