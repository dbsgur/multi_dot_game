import { Slot } from '../net/protocol';
import { BAG, ITEMS, type Item, REBIRTH, SHOP, powerOf, skillsOf } from './data';
import { isSupport, ratioOf } from './skill-power';
import type { ItemStack, World } from './world';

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

/** 무기를 끼우는 칸. 손, 예비, 추가 칸 차례다. */
const WEAPON_SLOTS: readonly number[] = [
  Slot.Main,
  Slot.Spare,
  ...Array.from({ length: REBIRTH.max_slots }, (_, i) => Slot.Extra + i),
];

export function isExtraSlot(slot: number): boolean {
  return slot >= Slot.Extra && WEAPON_SLOTS.includes(slot);
}

/** 낀 무기들. 손에 든 것부터 칸 차례다. 서버는 바꿀 때 이 차례를 지켜 돌린다. */
export function armsOf(items: readonly ItemStack[]): ItemStack[] {
  return WEAPON_SLOTS.flatMap((slot) => items.find((stack) => stack.slot === slot && itemOf(stack)) ?? []);
}

/** 손에 든 것 다음의 무기. 스킬 줄의 무기 칸이 이것을 보여 준다. 하나뿐이면 null. */
export function nextArm(items: readonly ItemStack[]): ItemStack | null {
  return armsOf(items)[1] ?? null;
}

/** 낀 무기들. 바꿔 들어도 자리가 그대로이도록 먼저 얻은 것이 앞에 오게 돌려 놓는다. */
export function rackOf(items: readonly ItemStack[]): ItemStack[] {
  const arms = armsOf(items);
  const first = arms.findIndex(({ uid }) => uid === Math.min(...arms.map((arm) => arm.uid)));
  return [...arms.slice(first), ...arms.slice(0, first)];
}

/** 가방에 든 것. 낀 것은 칸을 차지하지 않는다. */
export function bagOf(items: readonly ItemStack[]): ItemStack[] {
  return items.filter((stack) => stack.slot === Slot.Bag && itemOf(stack));
}

export function isBagFull(items: readonly ItemStack[]): boolean {
  return bagOf(items).length >= BAG.size;
}

/** 견주어 볼, 지금 낀 것. 무기는 같은 종류를 끼고 있으면 그 가운데 센 것과, 아니면 손에 든 것과 비교한다. */
export function rivalOf(items: readonly ItemStack[], stack: ItemStack): ItemStack | null {
  const item = itemOf(stack);
  if (!item || stack.slot !== Slot.Bag) return null;
  if (item.slot !== 'weapon') {
    const slot = item.slot === 'armor' ? Slot.Armor : Slot.Accessory;
    return items.find((other) => other.slot === slot) ?? null;
  }
  const arms = armsOf(items);
  const attackOf = (arm: ItemStack) => powerOf(itemOf(arm)!, arm.plus).atk;
  const [strongest] = arms
    .filter((arm) => itemOf(arm)!.weapon === item.weapon)
    .sort((a, b) => attackOf(b) - attackOf(a));
  return strongest ?? arms[0] ?? null;
}

/**
 * 낀 것보다 좋은 무기나 갑옷인지. 레벨이 모자라 아직 못 끼는 것도 친다.
 * 종류가 다른 무기는 바꿔 들면 스킬까지 달라져 견줄 수 없다.
 */
export function isBetter(items: readonly ItemStack[], stack: ItemStack): boolean {
  const item = itemOf(stack);
  if (!item || item.slot === 'accessory') return false;
  const rival = rivalOf(items, stack);
  const rivalItem = rival && itemOf(rival);
  if (!rivalItem) return item.slot === 'armor';
  if (rivalItem.weapon !== item.weapon) return false;
  const key = item.slot === 'armor' ? 'def' : 'atk';
  return powerOf(item, stack.plus)[key] > powerOf(rivalItem, rival.plus)[key];
}

export interface StatLine {
  label: string;
  value: number;
  /** 낀 것과의 차이. 견줄 것이 아니면 null. */
  diff: number | null;
  unit: '' | '%';
}

const STAT_LABELS = { atk: '공격력', def: '방어력', hp: '체력', mp: '마력' } as const;

/** 무기 번호 순서로 쌓은 것 9개씩. 오브와 염주가 얼마나 센지를 정한다. */
export interface Mastery {
  /** 전념. */
  focus: readonly number[];
  /** 공격력 은혜. */
  powers: readonly number[];
}

export function masteryOf({ focus, boons }: Pick<World, 'focus' | 'boons'>): Mastery {
  return { focus: focus.counts, powers: boons.powers };
}

export function statLines(items: readonly ItemStack[], stack: ItemStack, mastery: Mastery): StatLine[] {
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
  const support = supportOf(item, stack.plus, mastery);
  if (support) {
    const before =
      rivalItem?.weapon === item.weapon ? supportOf(rivalItem, rival!.plus, mastery)!.percent : null;
    const diff = compares && before !== null ? round1(support.percent - before) : null;
    lines.push({ label: support.name, value: support.percent, diff, unit: '%' });
  }
  return lines;
}

/** 오브와 염주의 첫 스킬이 얼마나 센지. 다른 무기면 null. */
export function supportOf(
  item: Item,
  plus: number,
  { focus, powers }: Mastery,
): { name: string; percent: number } | null {
  if (item.weapon === null || !isSupport(item.weapon)) return null;
  const skill = skillsOf(item.weapon).find(({ order }) => order === 0)!;
  const caster = {
    focus: focus[item.weapon - 1] ?? 0,
    weaponAtk: powerOf(item, plus).atk,
    boon: powers[item.weapon - 1] ?? 0,
  };
  return { name: skill.name, percent: percentOf(ratioOf(skill, skill.effects[0]!, caster)) };
}

export interface Upgrade {
  cost: number;
  /** 0~1. */
  chance: number;
  /** 성공하면 바뀌는 숫자. */
  changes: { label: string; from: string; to: string }[];
}

/** 한 번 강화하는 데 드는 것과 얻는 것. 더 강화할 수 없으면 null. */
export function upgradeOf({ item: id, plus }: ItemStack, mastery: Mastery): Upgrade | null {
  const item = ITEMS.get(id);
  const { max, chance, cost_base } = SHOP.enhance;
  if (!item || plus >= max) return null;
  const [now, next] = [powerOf(item, plus), powerOf(item, plus + 1)];
  const changes: Upgrade['changes'] = (['atk', 'def', 'hp', 'mp'] as const)
    .filter((key) => next[key] > 0)
    .map((key) => ({ label: STAT_LABELS[key], from: `${now[key]}`, to: `${next[key]}` }));
  const support = supportOf(item, plus, mastery);
  if (support) {
    const { percent } = supportOf(item, plus + 1, mastery)!;
    changes.push({ label: support.name, from: percentText(support.percent), to: percentText(percent) });
  }
  // 적힌 것보다 높은 수치에는 마지막 확률이 이어진다.
  const odds = chance[Math.min(plus, chance.length - 1)]!;
  return { cost: cost_base[item.tier - 1]! * (plus + 1), chance: odds, changes };
}

/** 팔기 전에 한 번 더 물어볼 것. 강화한 것과 희귀는 되돌릴 수 없는 손해가 크다. */
export function isPrecious(stack: ItemStack): boolean {
  return stack.plus > 0 || (itemOf(stack)?.grade ?? 0) >= RARE;
}

/** 0~1을 소수 한 자리까지의 백분율로. */
export function percentOf(ratio: number): number {
  return round1(ratio * 100);
}

export function percentText(percent: number): string {
  return `${percent.toFixed(1)}%`;
}

/** 28.75처럼 딱 가운데인 값이 소수 오차 때문에 내려가지 않게 한다. */
function round1(value: number): number {
  return Math.round(value * 10 + 1e-6) / 10;
}
