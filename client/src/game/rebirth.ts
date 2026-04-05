import { Boon, Slot } from '../net/protocol';
import {
  BAG,
  ITEMS,
  type Item,
  MAX_LEVEL,
  REBIRTH,
  type Skill,
  WEAPONS,
  kindOf,
  powerOf,
  skillsOf,
  weaponOf,
} from './data';
import type { ItemStack, Stats } from './world';

/** 환생하며 고른 은혜의 횟수. 무기마다의 것은 무기 번호 순서다. */
export interface Boons {
  /** 무기 칸과 함께 전념할 수 있는 무기. */
  slots: number;
  speed: number;
  cooldowns: readonly number[];
  powers: readonly number[];
}

const none = WEAPONS.map(() => 0);
export const NO_BOONS: Boons = { slots: 0, speed: 0, cooldowns: none, powers: none };

const MAX_U16 = 0xffff;

/** 환생한 횟수. 고른 은혜를 모두 더한 수다. */
export function rebirthsOf({ slots, speed, cooldowns, powers }: Boons): number {
  return [slots, speed, ...cooldowns, ...powers].reduce((sum, count) => sum + count, 0);
}

/** 머리 위에 적는 이름. "환생3 하늘" */
export function tagText({ name, rebirths }: { name: string; rebirths: number }): string {
  return rebirths > 0 ? `환생${rebirths} ${name}` : name;
}

/** 열려 있는 무기 칸의 번호. 손, 예비, 추가 칸 차례다. */
export function openSlots({ slots }: Boons): number[] {
  return [Slot.Main, Slot.Spare, ...Array.from({ length: slots }, (_, i) => Slot.Extra + i)];
}

/** 함께 전념할 수 있는 무기의 수. */
export function mostFocused({ slots }: Boons): number {
  return 1 + slots;
}

/** 한 칸 걷는 시간. */
export function stepMsOf({ speed }: Boons): number {
  return REBIRTH.step_ms[speed] ?? REBIRTH.step_ms.at(-1)!;
}

/** 공격력 은혜를 `count`번 고른 무기의 공격력. `sum`은 레벨과 낀 장비를 합친 것. */
export function boostedAtk(sum: number, count: number): number {
  return Math.floor((sum * powerPercent(count)) / 100);
}

/** 공격력에 곱하는 백분율. */
export function powerPercent(count: number): number {
  return 100 + REBIRTH.atk_percent * count;
}

/** 최대 체력과 방어력에 곱하는 백분율. 무엇을 골랐든 환생한 횟수만큼 오른다. */
export function bodyPercent(rebirths: number): number {
  return 100 + REBIRTH.body_percent * rebirths;
}

/** `rebirths`번 환생한 사람의 최대 체력이나 방어력. `sum`은 레벨과 낀 장비를 합친 것. */
export function boostedBody(sum: number, rebirths: number): number {
  return Math.floor((sum * bodyPercent(rebirths)) / 100);
}

/** 최대 마력에 곱하는 백분율. 무엇을 골랐든 환생한 횟수만큼 오르다가 멈춘다. */
export function mpPercent(rebirths: number): number {
  return 100 + Math.min(REBIRTH.mp_percent * rebirths, REBIRTH.mp_max_percent);
}

/** `rebirths`번 환생한 사람의 최대 마력. `sum`은 레벨과 낀 장비를 합친 것. */
export function boostedMp(sum: number, rebirths: number): number {
  return Math.floor((sum * mpPercent(rebirths)) / 100);
}

/** 환생할 때마다 저절로 오르는 마력. 다 올랐으면 null. "최대 마력 +2% → +4%" */
export function mpGainText(rebirths: number): string | null {
  const [now, next] = [rebirths, rebirths + 1].map((count) => mpPercent(count) - 100);
  if (next === now) return null;
  return `최대 마력 ${now! > 0 ? `+${now}% → ` : ''}+${next}%`;
}

/** 환생할 때마다 저절로 오르는 것. "최대 체력과 방어력 +10% → +20%" */
export function bodyGainText(rebirths: number): string {
  const [now, next] = [rebirths, rebirths + 1].map((count) => bodyPercent(count) - 100);
  return `최대 체력과 방어력 ${now! > 0 ? `+${now}% → ` : ''}+${next}%`;
}

/** 재사용 은혜를 `count`번 고른 무기의 스킬을 다시 쓰기까지의 시간. */
export function cooldownOf({ cooldown_ms }: Pick<Skill, 'cooldown_ms'>, count: number): number {
  const least = (cooldown_ms * REBIRTH.cooldown_min_percent) / 100;
  return Math.max(cooldown_ms - REBIRTH.cooldown_step_ms * count, least);
}

/** 재사용 은혜를 한 번 더 고르면 줄어드는 스킬이 있는지. */
export function canShorten(kind: number, count: number): boolean {
  return skillsOf(kind).some((skill) => cooldownOf(skill, count + 1) < cooldownOf(skill, count));
}

/** 어느 무기의 것인지도 골라야 하는 은혜인지. */
export function needsWeapon(boon: number): boolean {
  return boon === Boon.Cooldown || boon === Boon.Power;
}

/** 더 고를 수 있는지. `kind`는 `needsWeapon`일 때만 본다. */
export function canPick(boons: Boons, boon: number, kind: number): boolean {
  if (boon === Boon.Slot) return boons.slots < REBIRTH.max_slots;
  if (boon === Boon.Speed) return boons.speed < REBIRTH.step_ms.length - 1;
  if (boon === Boon.Cooldown) return canShorten(kind, boons.cooldowns[kind - 1] ?? 0);
  return boon === Boon.Power;
}

/** 은혜 하나를 더 고른 뒤. */
export function withBoon(boons: Boons, boon: number, kind: number): Boons {
  const add = (counts: readonly number[], most: number) =>
    counts.map((count, i) => (i === kind - 1 ? Math.min(most, count + 1) : count));
  if (boon === Boon.Slot) return { ...boons, slots: boons.slots + 1 };
  if (boon === Boon.Speed) return { ...boons, speed: boons.speed + 1 };
  if (boon === Boon.Cooldown) return { ...boons, cooldowns: add(boons.cooldowns, 0xff) };
  return { ...boons, powers: add(boons.powers, MAX_U16) };
}

/** 지금까지 합친 은혜 하나. "카타나 공격력 +30%" */
export function boonText(boons: Boons, boon: number, kind: number): string {
  const { name } = weaponOf(kind);
  if (boon === Boon.Slot) return `무기 칸 ${openSlots(boons).length}개, 함께 전념 ${mostFocused(boons)}종류`;
  if (boon === Boon.Cooldown) return `${name} 스킬 재사용 ${shortenedBy(boons, kind)}초 감소`;
  if (boon === Boon.Power) return `${name} 공격력 +${powerPercent(boons.powers[kind - 1] ?? 0) - 100}%`;
  return `이동 속도 +${speedPercent(boons)}%`;
}

/** 이번에 고르면 달라지는 것. "카타나 공격력 +20% → +30%" */
export function gainText(boons: Boons, boon: number, kind: number): string {
  const after = withBoon(boons, boon, kind);
  if (boon === Boon.Slot) {
    return (
      `무기 칸 ${openSlots(boons).length}개 → ${openSlots(after).length}개, ` +
      `함께 전념 ${mostFocused(boons)}종류 → ${mostFocused(after)}종류`
    );
  }
  if (boon === Boon.Cooldown) {
    const before = shortenedBy(boons, kind);
    const from = before > 0 ? `${before}초 → ` : '';
    return `${weaponOf(kind).name} 스킬 재사용 ${from}${shortenedBy(after, kind)}초 감소`;
  }
  if (boon === Boon.Power) return `${boonText(boons, boon, kind)} → +${powerPercent(after.powers[kind - 1]!) - 100}%`;
  return `${boonText(boons, boon, kind)} → +${speedPercent(after)}%`;
}

/** 두 상태 사이에 늘어난 은혜. 그대로면 null. */
export function pickedBetween(before: Boons, after: Boons): { boon: number; kind: number } | null {
  if (after.slots > before.slots) return { boon: Boon.Slot, kind: 0 };
  if (after.speed > before.speed) return { boon: Boon.Speed, kind: 0 };
  const grown = (key: 'cooldowns' | 'powers') =>
    after[key].findIndex((count, i) => count > (before[key][i] ?? 0)) + 1;
  if (grown('cooldowns') > 0) return { boon: Boon.Cooldown, kind: grown('cooldowns') };
  if (grown('powers') > 0) return { boon: Boon.Power, kind: grown('powers') };
  return null;
}

function shortenedBy({ cooldowns }: Boons, kind: number): number {
  return ((cooldowns[kind - 1] ?? 0) * REBIRTH.cooldown_step_ms) / 1000;
}

function speedPercent(boons: Boons): number {
  return Math.round((REBIRTH.step_ms[0]! / stepMsOf(boons)) * 100) - 100;
}

/** 지금 환생하면 장비가 어떻게 되는지. */
export interface GearAfter {
  /** 환생한 뒤에 가진 것 전부. 새로 받는 무기의 번호는 서버만 안다. */
  items: readonly ItemStack[];
  /** 손에 들 무기. */
  hand: ItemStack;
  /** 가진 것 가운데 들 것이 없어 새로 받는지. */
  isNew: boolean;
  /** 끼고 있다가 가방으로 가는 것. */
  removed: readonly ItemStack[];
}

/** `nextUid`는 새로 받을 무기의 번호. 화면은 몰라도 된다. */
export function gearAfter(items: readonly ItemStack[], nextUid = 0): GearAfter {
  const levelOf = ({ item }: ItemStack) => ITEMS.get(item)?.level ?? MAX_LEVEL;
  const attackOf = ({ item, plus }: ItemStack) => powerOf(ITEMS.get(item)!, plus).atk;
  const kind = kindOf(items.find(({ slot }) => slot === Slot.Main)?.item ?? 0);
  const [best] = items
    .filter((stack) => ITEMS.get(stack.item)?.weapon === kind && levelOf(stack) <= 1)
    .sort((a, b) => attackOf(b) - attackOf(a) || a.uid - b.uid);
  const hand = { ...(best ?? { uid: nextUid, item: startingWeapon(kind).id, plus: 0 }), slot: Slot.Main };
  const after = items.map((stack) => {
    if (stack === best) return hand;
    const stays = stack.slot !== Slot.Main && levelOf(stack) <= 1;
    return stays ? stack : { ...stack, slot: Slot.Bag };
  });
  return {
    items: best ? after : [...after, hand],
    hand,
    isNew: !best,
    removed: items.filter(({ slot }, i) => slot !== Slot.Bag && after[i]!.slot === Slot.Bag),
  };
}

/** 그 종류의 1단계 일반 무기. */
export function startingWeapon(kind: number): Item {
  return [...ITEMS.values()].find(({ weapon, tier, grade }) => weapon === kind && tier === 1 && grade === 0)!;
}

/** 환생하지 못하는 까닭. */
export const TOO_LOW_TEXT = `${MAX_LEVEL}레벨이 되면 환생할 수 있습니다.`;
export const NOT_IN_TOWN_TEXT = '안전 구역 안에서만 환생할 수 있습니다.';
export function crowdedText(over: number): string {
  return `가방을 ${over}칸 더 비워야 환생할 수 있습니다.`;
}

/** 가방 칸을 차지하는 것의 수. */
export function bagCount(items: readonly ItemStack[]): number {
  return items.filter(({ slot, item }) => slot === Slot.Bag && ITEMS.has(item)).length;
}

/** 환생한 뒤의 가방이 넘치는 칸 수. 넘치지 않으면 0. */
export function overflowOf({ items }: GearAfter): number {
  return Math.max(0, bagCount(items) - BAG.size);
}

/** 지금 환생할 수 없는 이유. 처음 걸리는 것 하나만 말하고, 할 수 있으면 null. */
export function whyNotReborn({ level }: Pick<Stats, 'level'>, inTown: boolean, over: number): string | null {
  if (level < MAX_LEVEL) return TOO_LOW_TEXT;
  if (!inTown) return NOT_IN_TOWN_TEXT;
  return over > 0 ? crowdedText(over) : null;
}
