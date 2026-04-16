import { Dir, FocusBand, PROTOCOL_VERSION, type ServerMsg, type ServerMsgOf, Slot } from '../net/protocol';
import { ITEMS, type Item, WEAPONS } from './data';
import { MAP, WorldMap, cellOf } from './map';
import { TILES } from './tiles';
import { STEP_MS } from './motion';
import { type Boons, NO_BOONS } from './rebirth';
import { type ItemStack, type Monster, World } from './world';

/** 시험에서 내 캐릭터의 번호. */
export const ME = 7;
/** 초급 사냥터의 풀밭. 시험용 맵은 모두 걸을 수 있다. */
export const FIELD = { x: 160, y: 128 };

export const TOWN = { x: 128, y: 128 };

/** 무기의 종류. 이름은 `weapons.json`의 `key`와 같다. */
export const Weapon = { Glaive: 1, Katana: 2, Staff: 6, Bow: 7, Orb: 8, Beads: 9 } as const;

export function welcome(at = FIELD): ServerMsg {
  return {
    type: 'Welcome', version: PROTOCOL_VERSION, self_id: ME, map_hash: 1, ...at, dir: Dir.Down,
    guest: true, admin: false, look: 0, name: '나그네',
  };
}

export function stats(change: Partial<ServerMsgOf<'Stats'>> = {}): ServerMsgOf<'Stats'> {
  return {
    type: 'Stats', level: 1, exp: 0, exp_need: 20, hp: 72, max_hp: 72, mp: 22, max_mp: 22, atk: 10,
    def: 3, gold: 0, hp_potion: 0, mp_potion: 0, ...change,
  };
}

/** 종류마다의 1단계 일반 무기. */
export function weaponItem(kind: number): number {
  const basic = ({ weapon, tier, grade }: Item) => weapon === kind && tier === 1 && grade === 0;
  return [...ITEMS.values()].find(basic)!.id;
}

/** 그 종류의 무기를 손에 들고, `more`를 더 가진 가방. */
export function holding(kind: number, ...more: Omit<ItemStack, 'uid'>[]): ServerMsgOf<'Inventory'> {
  const held = { item: weaponItem(kind), plus: 0, slot: Slot.Main };
  return { type: 'Inventory', items: [held, ...more].map((stack, i) => ({ uid: i + 1, ...stack })) };
}

export function spare(kind: number): Omit<ItemStack, 'uid'> {
  return { item: weaponItem(kind), plus: 0, slot: Slot.Spare };
}

/**
 * `band`는 `bandOf`로 만든다. `counts`는 무기의 종류마다 쌓인 전념의 수.
 * `most`는 함께 이어 갈 수 있는 무기의 수로, 서버의 메시지에는 없고 화면이 셈하는 값이다.
 */
export function focus(
  band: number = FocusBand.None,
  counts: Record<number, number> = {},
  most = 1,
): ServerMsgOf<'Focus'> & { most: number } {
  return { type: 'Focus', band, counts: WEAPONS.map(({ id }) => counts[id] ?? 0), most };
}

/** 적지 않은 은혜는 없는 것이다. */
export function boons(change: Partial<Boons> = {}): ServerMsgOf<'Boons'> {
  const { slots, speed, cooldowns, powers } = { ...NO_BOONS, ...change };
  return { type: 'Boons', slots, speed, cooldowns: [...cooldowns], powers: [...powers] };
}

/** 내 자리에서 `dx`, `dy`만큼 떨어진 먹물 토끼. */
export function inkRabbit(id: number, dx: number, dy = 0): ServerMsg {
  const { x, y } = FIELD;
  return { type: 'EnterMonster', id, kind: 1, x: x + dx, y: y + dy, dir: Dir.Left, hp_pct: 100 };
}

/** 내 자리에서 `dx`만큼 떨어진 사람. */
export function visitor(id: number, dx = -1, weapon: number = Weapon.Katana, flags = 0): ServerMsg {
  return {
    type: 'EnterPlayer', id, x: FIELD.x + dx, y: FIELD.y, dir: Dir.Down, level: 3, hp_pct: 100,
    weapon: weaponItem(weapon), weapon_plus: 0, armor: 0, accessory: 0, flags, rebirths: 0, step_ms: STEP_MS,
    look: 0, name: `손님${id}`,
  };
}

/** 시각 `now`에 틱 하나로 묶어 보낸다. */
export function receive(world: World, now: number, ...msgs: ServerMsg[]): void {
  world.apply({ tick: now / 100, msgs }, now);
}

/** `kind` 종류의 무기를 들고 접속한 세계. */
export function worldWith(kind: number, ...msgs: ServerMsg[]): World {
  const world = new World(new WorldMap(new Uint8Array(MAP.width * MAP.height)));
  receive(world, 1000, welcome(), stats(), holding(kind), focus(), ...msgs);
  return world;
}

/** 그 칸을 걸을 수 없는 벽으로 바꾼다. */
export function wall(world: World, x: number, y: number): void {
  world.map.cells[cellOf(x, y)] = TILES.find((tile) => !tile.walkable)!.id;
}

export function monsterOf(world: World, id: number): Monster {
  return world.entities.get(id) as Monster;
}
