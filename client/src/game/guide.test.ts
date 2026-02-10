import { describe, expect, it } from 'vitest';
import type { ServerMsgOf } from '../net/protocol';
import { Slot } from '../net/protocol';
import { ITEMS } from './data';
import { Guide } from './guide';
import { TOWN, Weapon, holding, receive, spare, stats, weaponItem, worldWith } from './testing';

const { Katana, Bow } = Weapon;
const GATE = { x: 152, y: 128 };
const itemOf = (key: string) => [...ITEMS.values()].find((item) => item.key === key)!.id;
const stack = (key: string, slot: number, plus = 0) => ({ item: itemOf(key), plus, slot });
const robe = stack('cotton_robe', Slot.Armor);

/** 이 상황에서 처음 뜨는 안내의 이름. */
function firstHint(
  change: Partial<ServerMsgOf<'Stats'>>,
  ...more: Parameters<typeof holding>[1][]
): string | null {
  const world = worldWith(Katana, stats(change), holding(Katana, ...more.map((one) => one!)));
  const guide = new Guide();
  guide.update(world);
  return guide.hint?.id ?? null;
}

describe('첫 안내', () => {
  it('걷기, 마을 나가기, 싸우기를 차례로 알려 주고 첫 경험치를 얻으면 끝난다', () => {
    const world = worldWith(Katana);
    world.me.teleport(TOWN.x, TOWN.y);
    const guide = new Guide();
    const at = (x: number, y: number) => {
      world.me.teleport(x, y);
      guide.update(world);
      return guide.hint?.id ?? null;
    };
    expect(at(TOWN.x, TOWN.y)).toBe('walk');
    expect(at(130, 129)).toBe('leave_town');
    expect(at(GATE.x, GATE.y)).toBe('attack');
    // 싸우다 쓰러져 마을에서 깨어나면 나가는 길부터 다시 알려 준다.
    expect(at(TOWN.x, TOWN.y)).toBe('leave_town');
    expect(at(GATE.x, GATE.y)).toBe('attack');
    receive(world, 2000, stats({ exp: 11 }));
    expect(at(GATE.x, GATE.y)).toBeNull();
    receive(world, 3000, stats({ exp: 0, level: 2 }));
    expect(at(GATE.x, GATE.y)).toBeNull();
  });

  it('30골드가 모이면 옷부터, 입고 나면 다른 무기를 권한다', () => {
    expect(firstHint({ exp: 5, gold: 29 })).toBeNull();
    expect(firstHint({ exp: 5, gold: 30 })).toBe('armor');
    expect(firstHint({ exp: 5, gold: 30 }, robe)).toBe('second_weapon');
    // 5레벨부터는 무기를 바꾸면 전념이 깨질 수 있으므로 권하지 않는다.
    expect(firstHint({ level: 5, gold: 30 }, robe)).toBeNull();
  });

  it('다른 종류의 무기를 얻으면 예비 칸에 끼우라고 하고, 끼웠으면 그만한다', () => {
    const bow = { item: weaponItem(Bow), plus: 0, slot: Slot.Bag };
    expect(firstHint({ exp: 5 }, bow)).toBe('spare');
    expect(firstHint({ exp: 5 }, spare(Bow))).toBeNull();
  });

  it('같은 종류의 더 센 무기는 낄 수 있을 때만 알린다', () => {
    expect(firstHint({ exp: 5 }, stack('katana_1b', Slot.Bag))).toBe('better_weapon');
    expect(firstHint({ exp: 5 }, stack('katana_1a', Slot.Bag))).toBeNull();
    expect(firstHint({ exp: 5 }, stack('katana_2a', Slot.Bag))).toBeNull();
  });

  it('5~10레벨에 180골드가 모이면 강화를, 11레벨에는 새 장비를 권한다', () => {
    expect(firstHint({ level: 4, gold: 180 }, robe, spare(Bow))).toBeNull();
    expect(firstHint({ level: 5, gold: 180 }, robe)).toBe('enhance');
    expect(firstHint({ level: 10, gold: 179 }, robe)).toBeNull();
    expect(firstHint({ level: 11 }, robe)).toBe('second_tier');
  });

  it('체력이 절반 아래면 물약이 가장 먼저고, 가진 수를 넣어 알린다', () => {
    const world = worldWith(Katana, stats({ hp: 35, hp_potion: 5 }));
    const guide = new Guide();
    guide.update(world);
    expect(guide.hint).toMatchObject({ id: 'potion' });
    expect(guide.hint!.text).toContain('(5개 있음)');
    expect(firstHint({ exp: 5, hp: 35, hp_potion: 0 })).toBeNull();
    expect(firstHint({ level: 11, hp: 35, hp_potion: 5 }, robe)).toBe('second_tier');
  });

  it('한 번 끝났거나 닫은 안내는 다시 뜨지 않는다', () => {
    const world = worldWith(Katana, stats({ exp: 5, gold: 30 }));
    const guide = new Guide();
    const hintAt = (now: number, gold: number) => {
      receive(world, now, stats({ exp: 5, gold }));
      guide.update(world);
      return guide.hint?.id ?? null;
    };
    expect([hintAt(2000, 30), hintAt(2100, 0), hintAt(2200, 30)]).toEqual(['armor', null, null]);

    const other = new Guide();
    other.update(world);
    other.dismiss();
    other.update(world);
    expect(other.hint).toBeNull();
  });
});
