import type { WebSocketRoute } from '@playwright/test';
import weaponData from '../../../shared/data/weapons.json' with { type: 'json' };
import { BOSS, ITEMS, MONSTERS, kindOf, powerOf, weaponOf } from '../../src/game/data';
import { type Boons, boostedAtk, boostedBody, boostedMp, rebirthsOf, stepMsOf } from '../../src/game/rebirth';
import type { ItemStack } from '../../src/game/world';
import { PlayerFlag, type ServerMsg, Slot, StatusKind } from '../../src/net/protocol';

/** 걸려 있는 효과 하나. `value`는 0~1. */
export interface Lasting {
  value: number;
  /** 끝나는 틱. */
  until: number;
  src: number;
}

export interface Member {
  id: number;
  name: string;
  level: number;
  exp: number;
  hp: number;
  mp: number;
  gold: number;
  hpPotion: number;
  mpPotion: number;
  items: ItemStack[];
  nextUid: number;
  /** `band`는 `Focus.band`와 같다. */
  focus: { counts: number[]; band: number };
  boons: Boons;
  blocked: string[];
  /** 가 본 안전지대의 비트. */
  visited: number;
  /** 바로 이동한 틱. */
  travelledAt: number;
  admin: boolean;
  guest: boolean;
  /** 고른 모습. `look.ts`의 `packLook`으로 묶은 값. */
  look: number;
  /** 마지막으로 모습을 바꾼 틱. */
  lookedAt: number;
  /** 살아나는 틱. 살아 있으면 null. */
  revivesAt: number | null;
  x: number;
  y: number;
  dir: number;
  steps: { seq: number; dir: number }[];
  /** 다음 칸을 뗄 수 있는 시각(ms). 한 칸이 틱으로 나누어떨어지지 않을 수 있다. */
  readyAt: number;
  /** 다시 쓸 수 있는 틱. 열쇠는 `Cooldown.skill`과 같다. */
  cooldowns: Map<number, number>;
  statuses: Map<number, Lasting>;
  /** 내리고 있는 독의 비. `power`는 쓴 순간에 정해진 힘. */
  rain: { power: number; startedAt: number; endsAt: number } | null;
  /** 스스로 돌아다니는지. */
  wanders: boolean;
  outbox: ServerMsg[];
  socket: WebSocketRoute | null;
}

export interface Foe {
  id: number;
  kind: number;
  x: number;
  y: number;
  hp: number;
  maxHp: number;
  /** 반격할 상대. */
  anger: Member | null;
  statuses: Map<number, Lasting>;
}

/** 가짜 서버의 부분들이 함께 쓰는 것. */
export interface Room {
  tick: number;
  readonly members: Map<number, Member>;
  readonly foes: Map<number, Foe>;
  broadcast(msg: ServerMsg): void;
}

export function heldBy({ items }: Member, slot: number): ItemStack | undefined {
  return items.find((stack) => stack.slot === slot);
}

/** 손에 든 무기의 item id. */
export function weaponItem(member: Member): number {
  return heldBy(member, Slot.Main)!.item;
}

/** 남들에게 보이는 무기. 종류와 강화 수치 가운데 하나라도 달라지면 알린다. */
export function weaponMsg(member: Member): ServerMsg & { type: 'Weapon' } {
  const { item, plus } = heldBy(member, Slot.Main)!;
  return { type: 'Weapon', id: member.id, item, plus };
}

/** 남들에게 보이는 갑옷과 장신구. 하나라도 달라지면 알린다. */
export function gearMsg(member: Member): ServerMsg & { type: 'Gear' } {
  const worn = (slot: number) => heldBy(member, slot)?.item ?? 0;
  return { type: 'Gear', id: member.id, armor: worn(Slot.Armor), accessory: worn(Slot.Accessory) };
}

export function weaponKind(member: Member): number {
  return kindOf(weaponItem(member));
}

/** 레벨, 무기, 장비로 정해지는 능력치. */
export function fullOf(member: Member): { hp: number; mp: number; atk: number; def: number } {
  const kind = weaponKind(member);
  const weapon = weaponOf(kind);
  const total = { hp: 0, mp: 0, atk: 0, def: 0 };
  for (const key of ['hp', 'mp', 'atk', 'def'] as const) {
    const [base, perLevel] = weaponData.base[key] as [number, number];
    // 곱한 값이 126 대신 125.99…가 되기도 한다.
    total[key] = Math.floor((base + perLevel * member.level) * weapon[key] + 1e-6);
    for (const slot of [Slot.Main, Slot.Armor, Slot.Accessory]) {
      const stack = heldBy(member, slot);
      if (stack) total[key] += powerOf(ITEMS.get(stack.item)!, stack.plus)[key];
    }
  }
  const rebirths = rebirthsOf(member.boons);
  const [hp, def] = [total.hp, total.def].map((sum) => boostedBody(sum, rebirths));
  const atk = boostedAtk(total.atk, member.boons.powers[kind - 1]!);
  return { hp: hp!, mp: boostedMp(total.mp, rebirths), atk, def: def! };
}

export function needOf(level: number): number {
  return 20 * level ** 2;
}

export function percentOf(now: number, max: number): number {
  return Math.ceil((now / max) * 100);
}

export function statsOf(member: Member): ServerMsg {
  const { level, exp, hp, mp, gold, hpPotion, mpPotion } = member;
  const full = fullOf(member);
  return {
    type: 'Stats', level, exp, exp_need: needOf(level), hp, max_hp: full.hp, mp, max_mp: full.mp,
    atk: full.atk, def: full.def, gold, hp_potion: hpPotion, mp_potion: mpPotion,
  };
}

export function enterPlayer(member: Member): ServerMsg {
  const { id, x, y, dir, level, name, hp, admin, revivesAt, boons, look } = member;
  return {
    type: 'EnterPlayer', id, x, y, dir, level, weapon: weaponItem(member), look, name,
    weapon_plus: heldBy(member, Slot.Main)!.plus,
    armor: gearMsg(member).armor,
    accessory: gearMsg(member).accessory,
    hp_pct: percentOf(hp, fullOf(member).hp), rebirths: rebirthsOf(boons), step_ms: stepMsOf(boons),
    flags: (revivesAt === null ? 0 : PlayerFlag.Dead) | (admin ? PlayerFlag.Admin : 0),
  };
}

export function boonsOf({ boons }: Member): ServerMsg {
  return { type: 'Boons', ...boons, cooldowns: [...boons.cooldowns], powers: [...boons.powers] };
}

export function enterMonster({ id, kind, x, y, hp, maxHp }: Foe): ServerMsg {
  return { type: 'EnterMonster', id, kind, x, y, dir: 2, hp_pct: percentOf(hp, maxHp) };
}

export function isBoss({ kind }: Foe): boolean {
  return kind === BOSS.id;
}

export function healthOf(kind: number): number {
  return MONSTERS.get(kind)!.hp ?? BOSS.hp_base;
}

/** 걸린 효과의 세기. 없으면 0. */
export function strengthOf({ statuses }: Member | Foe, kind: keyof typeof StatusKind): number {
  return statuses.get(StatusKind[kind])?.value ?? 0;
}
