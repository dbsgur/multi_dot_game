import { beforeEach, describe, expect, it } from 'vitest';
import tileData from '@shared/data/tiles.json' with { type: 'json' };
import { CooldownKey, Dir, PlayerFlag, type ServerMsg, Slot } from '../net/protocol';
import { bandOf } from './focus';
import { MAP, WorldMap, cellOf, fnv1a } from './map';
import { STEP_MS } from './motion';
import { Weapon, boons, focus, holding, spare, weaponItem, welcome } from './testing';
import { type Player, World } from './world';

const WATER = tileData.tiles.find(({ name }) => name === 'water')!.id;
const here = welcome({ x: 128, y: 127 });
const enter = (id: number, x = 130, y = 127): ServerMsg => ({
  type: 'EnterPlayer', id, x, y, dir: Dir.Left, level: 3, hp_pct: 100, weapon: 1, weapon_plus: 4,
  armor: 55, accessory: 0,
  flags: PlayerFlag.Admin, rebirths: 0, step_ms: STEP_MS, look: 9, name: `손님${id}`,
});

describe('World', () => {
  let world: World;
  beforeEach(() => {
    const cells = new Uint8Array(MAP.width * MAP.height);
    cells[cellOf(129, 127)] = WATER;
    world = new World(new WorldMap(cells));
    world.apply({ tick: 100, msgs: [here, enter(7), enter(8)] }, 1000);
  });

  it('나와 주변 사람을 따로 담는다', () => {
    expect(world.self).toMatchObject({ id: 7, name: '나그네', admin: false });
    expect(world.me.pose(1000)).toMatchObject({ x: 128, y: 127 });
    expect([...world.entities.keys()]).toEqual([8]);
    expect(world.entities.get(8)).toMatchObject({
      kind: 'player', name: '손님8', admin: true, level: 3, weapon: 1, weaponPlus: 4,
    });
  });

  it('모습은 접속할 때와 사람이 보일 때 받고, 바꿨다는 알림이 와야 바뀐다. 무기를 바꿔도 그대로다', () => {
    const looks = () => [world.self!.look, (world.entities.get(8) as Player).look];
    expect(looks()).toEqual([0, 9]);
    world.apply({ tick: 101, msgs: [{ type: 'Look', id: 7, look: 21 }, { type: 'Look', id: 8, look: 4 }] }, 1100);
    expect(looks()).toEqual([21, 4]);
    const msgs: ServerMsg[] = [holding(Weapon.Orb), { type: 'Weapon', id: 8, item: weaponItem(Weapon.Bow), plus: 0 }];
    world.apply({ tick: 102, msgs }, 1200);
    expect(looks()).toEqual([21, 4]);
    // 보이지 않는 사람이나 몬스터의 알림은 흘려보낸다.
    world.apply({ tick: 103, msgs: [{ type: 'Look', id: 99, look: 1 }] }, 1300);
    expect(looks()).toEqual([21, 4]);
  });

  it('남의 갑옷과 장신구는 보일 때와 바뀔 때 받고, 내 것은 가방에서 읽는다', () => {
    const [ARMOR, ACCESSORY] = [55, 61];
    expect(world.entities.get(8)).toMatchObject({ armor: ARMOR, accessory: 0 });
    const msgs: ServerMsg[] = [
      { type: 'Gear', id: 8, armor: 0, accessory: ACCESSORY }, { type: 'Gear', id: 7, armor: 60, accessory: 66 },
    ];
    world.apply({ tick: 101, msgs }, 1100);
    expect(world.entities.get(8)).toMatchObject({ armor: 0, accessory: ACCESSORY });
    expect(world.self).toMatchObject({ armor: 0, accessory: 0 });

    const worn = [
      { item: ARMOR, plus: 0, slot: Slot.Armor }, { item: ACCESSORY, plus: 2, slot: Slot.Accessory },
      { item: 56, plus: 0, slot: Slot.Bag },
    ];
    world.apply({ tick: 102, msgs: [holding(Weapon.Orb, ...worn)] }, 1200);
    expect(world.self).toMatchObject({ weapon: weaponItem(Weapon.Orb), armor: ARMOR, accessory: ACCESSORY });
    world.apply({ tick: 103, msgs: [holding(Weapon.Orb)] }, 1300);
    expect(world.self).toMatchObject({ armor: 0, accessory: 0 });
  });

  it('손에 든 무기는 가방의 손 칸에서 안다', () => {
    const { Orb, Bow } = Weapon;
    world.apply({ tick: 101, msgs: [holding(Orb, spare(Bow))] }, 1100);
    expect(world.self!.weapon).toBe(weaponItem(Orb));
    expect(world.worn(Slot.Spare)?.item).toBe(weaponItem(Bow));
    expect(world.worn(Slot.Armor)).toBeUndefined();
  });

  it('전념, 차단, 가 본 안전지대, 재사용 대기를 서버가 알려 준 대로 갖는다', () => {
    const msgs: ServerMsg[] = [
      focus(bandOf(Weapon.Bow), { [Weapon.Bow]: 2 }), { type: 'Blocked', names: ['심술'] },
      { type: 'Visited', zones: 3 },
      { type: 'Cooldown', skill: 9, ms: 3000 }, { type: 'Cooldown', skill: CooldownKey.Swap, ms: 1500 },
    ];
    world.apply({ tick: 101, msgs }, 1100);
    expect(world.focus).toMatchObject({ band: bandOf(Weapon.Bow), counts: [0, 0, 0, 0, 0, 0, 2, 0, 0] });
    expect(world.blocked).toEqual(['심술']);
    expect(world.visited).toBe(3);
    expect([...world.cooldowns]).toEqual([
      [9, { start: 1100, ms: 3000 }], [CooldownKey.Swap, { start: 1100, ms: 1500 }],
    ]);
  });

  it('은혜를 받으면 내 걸음, 함께 전념할 수 있는 수, 환생한 횟수가 바뀌고 다시 접속하면 처음으로 돌아간다', () => {
    const now = () => [world.me.stepMs, world.focus.most, world.self!.rebirths];
    expect(now()).toEqual([300, 1, 0]);
    world.apply({ tick: 101, msgs: [boons({ slots: 2, speed: 1 })] }, 1100);
    expect(now()).toEqual([200, 3, 3]);
    world.apply({ tick: 102, msgs: [focus(bandOf(Weapon.Bow))] }, 1200);
    expect(now()).toEqual([200, 3, 3]);
    world.apply({ tick: 103, msgs: [here] }, 1300);
    expect(now()).toEqual([300, 1, 0]);
  });

  it('남이 환생하면 1레벨이 되고 횟수와 걸음이 바뀌며, 그 자리에 두 이펙트가 겹친다', () => {
    world.apply({ tick: 101, msgs: [{ type: 'Reborn', id: 8, rebirths: 4, step_ms: 150 }] }, 1100);
    const other = world.entities.get(8)!;
    expect(other).toMatchObject({ level: 1, rebirths: 4 });
    // 흔들림을 메울 여유까지 400ms면 다 간다. 300ms 걸음이면 아직 가는 중이다.
    const moves = [{ id: 8, x: 131, y: 127, dir: Dir.Right }];
    world.apply({ tick: 104, msgs: [{ type: 'Moves', moves }] }, 1400);
    expect(other.motion.sample(1400 + 400).x).toBe(131);
    expect(world.effects.list.map(({ kind, owner }) => [kind, owner])).toEqual([
      ['levelup', other], ['revive', other],
    ]);
  });

  it('맵의 벽과 물로는 걷지 않는다', () => {
    expect(world.me.step(Dir.Right, 1000)).toEqual({ seq: 1, dir: Dir.Right });
    expect(world.me.pose(1300).x).toBe(128);
  });

  it('모르는 id의 이동과 나간 사람의 이동은 무시한다', () => {
    const moves = [
      { id: 8, x: 131, y: 127, dir: Dir.Right },
      { id: 999, x: 1, y: 1, dir: Dir.Up },
    ];
    world.apply({ tick: 101, msgs: [{ type: 'Moves', moves }] }, 1100);
    expect(world.entities.get(8)!.motion.sample(5000).x).toBe(131);
    world.apply({ tick: 102, msgs: [{ type: 'Leave', ids: [8] }, { type: 'Moves', moves }] }, 1200);
    expect(world.entities.size).toBe(0);
  });

  it('나타난 틱에 걸은 걸음도 따라간다', () => {
    const moves = [{ id: 9, x: 131, y: 127, dir: Dir.Right }];
    world.apply({ tick: 101, msgs: [enter(9), { type: 'Moves', moves }] }, 1100);
    expect(world.entities.get(9)!.motion.sample(5000)).toMatchObject({ x: 131, dir: Dir.Right });
  });

  it('id를 다시 쓴 사람에게 옛 데이터그램이 섞이지 않는다', () => {
    world.apply({ tick: 110, msgs: [{ type: 'Leave', ids: [8] }, enter(8, 140, 120)] }, 2000);
    const moves = [{ id: 8, x: 131, y: 127, dir: Dir.Right }];
    world.apply({ tick: 109, msgs: [{ type: 'Moves', moves }] }, 2010);
    expect(world.entities.get(8)!.motion.sample(5000)).toMatchObject({ x: 140, y: 120 });
  });

  it('순간이동은 나와 다른 사람을 구분한다', () => {
    const teleport = (id: number): ServerMsg => ({ type: 'Teleport', id, x: 10, y: 20 });
    world.apply({ tick: 103, msgs: [teleport(7), teleport(8), teleport(999)] }, 1300);
    expect(world.me.pose(1300)).toMatchObject({ x: 10, y: 20 });
    expect(world.entities.get(8)!.motion.sample(1300)).toMatchObject({ x: 10, y: 20 });
  });

  it('지난 틱을 달고 오는 Pong 때문에 움직임이 늦어지지 않는다', () => {
    const step = (tick: number, x: number): void => {
      const moves = [{ id: 8, x, y: 127, dir: Dir.Right }];
      world.apply({ tick, msgs: [{ type: 'Moves', moves }] }, tick * 100);
    };
    step(103, 131);
    for (let i = 0; i < 50; i++) {
      world.apply({ tick: 103, msgs: [{ type: 'Pong', t: 0 }] }, 10_700);
    }
    step(108, 132);
    expect(world.entities.get(8)!.motion.sample(10_880 + 150).x).toBeCloseTo(131.5);
  });

  it('서버가 다시 떠서 틱이 0부터 시작해도 움직임을 따라간다', () => {
    world.apply({ tick: 1, msgs: [here, enter(8)] }, 60_000);
    const moves = [{ id: 8, x: 131, y: 127, dir: Dir.Right }];
    world.apply({ tick: 4, msgs: [{ type: 'Moves', moves }] }, 60_300);
    expect(world.entities.get(8)!.motion.sample(60_301).x).toBe(130);
    expect(world.entities.get(8)!.motion.sample(60_800).x).toBe(131);
  });
});

describe('맵', () => {
  it('FNV-1a 32비트', () => {
    const bytes = (text: string) => new TextEncoder().encode(text);
    expect(fnv1a(bytes(''))).toBe(0x811c9dc5);
    expect(fnv1a(bytes('a'))).toBe(0xe40c292c);
    expect(fnv1a(bytes('foobar'))).toBe(0xbf9cf968);
  });
});
