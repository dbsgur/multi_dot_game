import weaponData from '../../../shared/data/weapons.json' with { type: 'json' };
import { BAG, ITEMS, SHOP } from '../../src/game/data';
import { armsOf } from '../../src/game/gear';
import { bagCount, canWear, openSlots, rebirthsOf } from '../../src/game/rebirth';
import type { ItemStack } from '../../src/game/world';
import { isInTown } from '../../src/game/zones';
import { type ClientMsg, CooldownKey, HitKind, RejectCode, Slot } from '../../src/net/protocol';
import { type Member, type Room, fullOf, gearMsg, heldBy, percentOf, statsOf, weaponMsg } from './fake-state';

const TICK_MS = 100;

type BagMsg = Extract<
  ClientMsg,
  { type: 'Swap' | 'Equip' | 'Unequip' | 'Sell' | 'Enhance' | 'Buy' | 'UsePotion' }
>;

/** 가방, 상점, 강화, 물약, 무기 교체. 되지 않으면 까닭을 `Reject`로 알린다. */
export function handleBag(room: Room, member: Member, msg: BagMsg): void {
  const before = weaponMsg(member);
  const wore = gearMsg(member);
  const full = fullOf(member);
  const code = run(room, member, msg);
  if (code !== null) {
    member.outbox.push({ type: 'Reject', code });
    return;
  }
  // 최대치가 바뀌면 비율을 지킨다.
  const now = fullOf(member);
  member.hp = Math.max(1, Math.floor((now.hp * member.hp) / full.hp));
  member.mp = Math.floor((now.mp * member.mp) / full.mp);
  const shown = weaponMsg(member);
  if (shown.item !== before.item || shown.plus !== before.plus) room.broadcast(shown);
  const wears = gearMsg(member);
  if (wears.armor !== wore.armor || wears.accessory !== wore.accessory) room.broadcast(wears);
  if (msg.type !== 'UsePotion') sendBag(member);
  member.outbox.push(statsOf(member));
}

export function sendBag(member: Member): void {
  member.outbox.push({ type: 'Inventory', items: member.items.map((stack) => ({ ...stack })) });
}

/** 가방에 장비를 넣고 그 uid를 돌려준다. */
export function addItem(member: Member, item: number, plus = 0, slot: number = Slot.Bag): number {
  const uid = member.nextUid++;
  member.items.push({ uid, item, plus, slot });
  return uid;
}

function run(room: Room, member: Member, msg: BagMsg): number | null {
  if (msg.type === 'Swap') return swap(room, member, msg.slot);
  if (msg.type === 'UsePotion') return drink(room, member, msg.kind);
  if (msg.type === 'Buy') return buy(member, msg.entry, msg.count);
  const stack = member.items.find(({ uid }) => uid === msg.uid);
  if (!stack) return RejectCode.NotFound;
  if (msg.type === 'Equip') return equip(member, stack, msg.slot);
  if (msg.type === 'Unequip') {
    if (stack.slot === Slot.Main) return RejectCode.NotFound;
    if (bagCount(member.items) >= BAG.size) return RejectCode.InventoryFull;
    stack.slot = Slot.Bag;
    return null;
  }
  if (!isInTown(member.x, member.y)) return RejectCode.OutOfRange;
  const item = ITEMS.get(stack.item)!;
  if (msg.type === 'Sell') {
    if (stack.slot !== Slot.Bag) return RejectCode.NotFound;
    member.items = member.items.filter((other) => other !== stack);
    member.gold += item.sell_price;
    return null;
  }
  return enhance(member, stack, item.tier);
}

/** `slot`의 무기가 손에 오도록 낀 무기들을 차례를 지켜 돌린다. */
function swap(room: Room, member: Member, slot: number): number | null {
  if (room.tick < (member.cooldowns.get(CooldownKey.Swap) ?? 0)) return RejectCode.Cooldown;
  const arms = armsOf(member.items);
  const places = arms.map((arm) => arm.slot);
  const turn = places.indexOf(slot);
  if (turn < 1) return RejectCode.NoSpare;
  arms.forEach((arm, i) => (arm.slot = places[(i - turn + arms.length) % arms.length]!));
  startCooldown(room, member, CooldownKey.Swap, weaponData.swap_cooldown_ms);
  return null;
}

function equip(member: Member, stack: ItemStack, slot: number): number | null {
  const item = ITEMS.get(stack.item)!;
  if (!canWear(rebirthsOf(member.boons), member.level, item.level)) return RejectCode.LevelTooLow;
  const fits =
    item.slot === 'weapon'
      ? openSlots(member.boons).includes(slot)
      : slot === (item.slot === 'armor' ? Slot.Armor : Slot.Accessory);
  if (!fits) return RejectCode.NotFound;
  const worn = heldBy(member, slot);
  if (worn) worn.slot = stack.slot;
  stack.slot = slot;
  return null;
}

function buy(member: Member, id: number, count: number): number | null {
  const entry = SHOP.entries.find((one) => one.id === id);
  if (!entry) return RejectCode.NotFound;
  if (!isInTown(member.x, member.y)) return RejectCode.OutOfRange;
  if (member.gold < entry.price * count) return RejectCode.NotEnoughGold;
  if (entry.item !== undefined) {
    if (bagCount(member.items) + count > BAG.size) return RejectCode.InventoryFull;
    for (let i = 0; i < count; i++) addItem(member, entry.item);
  } else {
    const key = entry.type === 'hp_potion' ? 'hpPotion' : 'mpPotion';
    if (member[key] + count > SHOP.potion.max) return RejectCode.PotionFull;
    member[key] += count;
  }
  member.gold -= entry.price * count;
  return null;
}

function enhance(member: Member, stack: ItemStack, tier: number): number | null {
  const { max, cost_base, chance } = SHOP.enhance;
  if (stack.plus >= max) return RejectCode.MaxEnhance;
  const cost = cost_base[tier - 1]! * (stack.plus + 1);
  if (member.gold < cost) return RejectCode.NotEnoughGold;
  member.gold -= cost;
  const ok = Math.random() < chance[Math.min(stack.plus, chance.length - 1)]!;
  if (ok) stack.plus += 1;
  member.outbox.push({ type: 'Enhanced', uid: stack.uid, ok, plus: stack.plus });
  return null;
}

function drink(room: Room, member: Member, kind: number): number | null {
  const [count, key, cooldown] =
    kind === 0
      ? (['hpPotion', 'hp', CooldownKey.HpPotion] as const)
      : (['mpPotion', 'mp', CooldownKey.MpPotion] as const);
  const max = fullOf(member)[key];
  if (member[count] === 0) return RejectCode.NoPotion;
  if (room.tick < (member.cooldowns.get(cooldown) ?? 0)) return RejectCode.Cooldown;
  if (member[key] >= max) return RejectCode.AlreadyFull;
  member[count] -= 1;
  member[key] = Math.min(max, member[key] + Math.floor(max * SHOP.potion.heal_ratio));
  startCooldown(room, member, cooldown, SHOP.potion.cooldown_ms);
  if (key === 'hp') {
    const { id } = member;
    room.broadcast({ type: 'Hit', src: id, dst: id, amount: 0, kind: HitKind.Heal, hp_pct: percentOf(member.hp, max) });
  }
  return null;
}

function startCooldown(room: Room, member: Member, key: number, ms: number): void {
  member.cooldowns.set(key, room.tick + ms / TICK_MS);
  member.outbox.push({ type: 'Cooldown', skill: key, ms });
}
