import { describe, expect, it } from 'vitest';
import type { ServerMsgOf } from '../net/protocol';
import { Slot } from '../net/protocol';
import { ITEMS } from './data';
import { Guide } from './guide';
import { TOWN, Weapon, boons, holding, receive, spare, stats, weaponItem, worldWith } from './testing';
import { ZONES, centerOf } from './zones';

const { Katana, Bow } = Weapon;
const GATE = { x: 152, y: 128 };
const EAST_TOWN = centerOf(ZONES.find(({ key }) => key === 'east_town')!);
const itemOf = (key: string) => [...ITEMS.values()].find((item) => item.key === key)!.id;
const stack = (key: string, slot: number, plus = 0) => ({ item: itemOf(key), plus, slot });
const robe = stack('cotton_robe', Slot.Armor);

/** 이 상황에서 처음 뜨는 안내의 이름. 따로 적지 않으면 물약은 넉넉하다. */
function firstHint(
  change: Partial<ServerMsgOf<'Stats'>>,
  ...more: Parameters<typeof holding>[1][]
): string | null {
  const world = worldWith(Katana, stats({ hp_potion: 5, ...change }), holding(Katana, ...more.map((one) => one!)));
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
    expect(at(EAST_TOWN.x, EAST_TOWN.y)).toBe('attack');
    receive(world, 2000, stats({ exp: 11 }));
    expect(at(GATE.x, GATE.y)).toBeNull();
    receive(world, 3000, stats({ exp: 0, level: 2 }));
    expect(at(GATE.x, GATE.y)).toBeNull();
  });

  it('30골드가 모이면 옷부터, 입고 나면 다른 무기를 권한다', () => {
    expect(firstHint({ exp: 5, gold: 29 })).toBeNull();
    expect(firstHint({ exp: 5, gold: 30 })).toBe('armor');
    expect(firstHint({ exp: 5, gold: 30 }, robe)).toBe('second_weapon');
    expect(firstHint({ level: 10, gold: 30 })).toBe('armor');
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

  it('입을 수 있는 옷이 가방에 있으면 사기 전에 입으라고 한다', () => {
    const cloth = stack('cotton_robe', Slot.Bag);
    expect(firstHint({ exp: 5, gold: 30 }, cloth)).toBe('wear_armor');
    expect(firstHint({ level: 10 }, cloth)).toBe('wear_armor');
    expect(firstHint({ level: 11 }, cloth)).toBe('second_tier');
    expect(firstHint({ level: 7, gold: 0 }, cloth, robe)).toBeNull();
    // 아직 입을 수 없는 옷은 없는 것과 같다.
    const leather = stack('leather_armor', Slot.Bag);
    expect(firstHint({ level: 7, gold: 0 }, leather)).toBeNull();
    expect(firstHint({ level: 7, gold: 30 }, leather)).toBe('armor');
  });

  it('5레벨을 넘어도 옷이 없으면 강화보다 옷을 먼저 권한다', () => {
    expect(firstHint({ level: 7, gold: 180 })).toBe('armor');
    expect(firstHint({ level: 11, gold: 180 })).toBe('second_tier');
  });

  it('물약이 떨어지면 살 수 있을 때 알리고, 샀다가 또 떨어지면 다시 알린다', () => {
    expect(firstHint({ level: 6, gold: 100, hp_potion: 0 })).toBe('no_potion');
    expect(firstHint({ level: 6, gold: 7, hp_potion: 0 })).toBeNull();
    expect(firstHint({ level: 11, gold: 100, hp_potion: 0 }, robe)).toBe('second_tier');

    const world = worldWith(Katana, holding(Katana, robe));
    const guide = new Guide();
    const hintAt = (now: number, hp_potion: number, gold = 20) => {
      receive(world, now, stats({ level: 6, gold, hp_potion }));
      guide.update(world);
      return guide.hint?.id ?? null;
    };
    expect([hintAt(2000, 0), hintAt(2100, 0, 3), hintAt(2200, 0)]).toEqual(['no_potion', null, 'no_potion']);
    expect(guide.hint!.text).toBe('체력 물약이 떨어졌습니다. 마을 광장 북쪽 상점에서 삽니다 (8골드)');
    // 닫으면 이번에는 그만하고, 다시 사서 다 쓰면 또 알린다.
    guide.dismiss();
    expect([hintAt(2300, 0), hintAt(2400, 1), hintAt(2500, 0)]).toEqual([null, null, 'no_potion']);
  });

  it('5~10레벨에 180골드가 모이면 강화를, 11레벨에는 새 장비를 권한다', () => {
    expect(firstHint({ level: 4, gold: 180 }, robe, spare(Bow))).toBeNull();
    expect(firstHint({ level: 5, gold: 180 }, robe)).toBe('enhance');
    expect(firstHint({ level: 10, gold: 179 }, robe)).toBeNull();
    expect(firstHint({ level: 11 }, robe)).toBe('second_tier');
  });

  it('11레벨에 더 좋은 장비가 가방에 있으면 사라고 하지 않고 바꿔 끼우라고 한다', () => {
    const world = worldWith(Katana);
    const guide = new Guide();
    const textWith = (...having: ReturnType<typeof stack>[]) => {
      const items = having.map((one, i) => ({ uid: i + 1, ...one }));
      receive(world, 2000, stats({ level: 11 }), { type: 'Inventory', items });
      guide.update(world);
      return guide.hint?.text ?? null;
    };
    const shop = '마을 상점에 새 무기와 갑옷이 있습니다. 지금 장비로 중급 구역은 위험합니다.';
    const bag = '가방(`I`)에 더 좋은 장비가 있습니다. 바꿔 끼우세요.';
    const wood = stack('katana_1a', Slot.Main);
    const bronze = (slot: number) => stack('katana_2a', slot);
    const leather = (slot: number) => stack('leather_armor', slot);

    expect(textWith(wood, robe)).toBe(shop);
    // 종류가 다른 무기, 단계가 같은 것, 아직 낄 수 없는 것은 바꿔 끼울 것이 아니다.
    expect(textWith(wood, robe, stack('bow_2a', Slot.Bag))).toBe(shop);
    expect(textWith(wood, robe, stack('katana_1b', Slot.Bag))).toBe(shop);
    expect(textWith(wood, robe, stack('katana_3a', Slot.Bag))).toBe(shop);
    expect(textWith(wood, robe, bronze(Slot.Bag))).toBe(bag);
    expect(textWith(bronze(Slot.Main), robe, stack('katana_1a', Slot.Bag))).toBe(shop);
    expect(textWith(bronze(Slot.Main), leather(Slot.Bag))).toBe(bag);
    expect(textWith(bronze(Slot.Main), leather(Slot.Armor))).toBeNull();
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
    const world = worldWith(Katana, stats({ exp: 5, gold: 30, hp_potion: 5 }));
    const guide = new Guide();
    const hintAt = (now: number, gold: number) => {
      receive(world, now, stats({ exp: 5, gold, hp_potion: 5 }));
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

  it('더 좋은 장비로 바꿔 끼우면 끝나고, 21레벨에 새 단계를 얻으면 다시 알린다', () => {
    const world = worldWith(Katana);
    const guide = new Guide();
    const hintAt = (level: number, ...having: ReturnType<typeof stack>[]) => {
      const items = having.map((one, i) => ({ uid: i + 1, ...one }));
      receive(world, 2000, stats({ level }), { type: 'Inventory', items });
      guide.update(world);
      return guide.hint?.id ?? null;
    };
    const [bronze, leather] = [stack('katana_2a', Slot.Main), stack('leather_armor', Slot.Armor)];
    const steel = stack('katana_2b', Slot.Bag);
    expect(hintAt(12, bronze, leather, steel)).toBe('second_tier');
    expect(hintAt(12, { ...steel, slot: Slot.Main }, leather)).toBeNull();
    const frost = stack('katana_3a', Slot.Bag);
    expect(hintAt(20, { ...steel, slot: Slot.Main }, leather, frost)).toBeNull();
    expect(hintAt(21, { ...steel, slot: Slot.Main }, leather, frost)).toBe('second_tier');
  });
});

describe('환생과 안내', () => {
  const worn = [stack('katana_3a', Slot.Main), stack('fur_armor', Slot.Armor)];
  const items = worn.map((one, i) => ({ uid: i + 1, ...one }));

  it('30레벨이 되면 환생할 수 있다고 한 번 알리고, 환생한 적이 있으면 알리지 않는다', () => {
    const world = worldWith(Katana, stats({ level: 29 }), { type: 'Inventory', items });
    const guide = new Guide();
    guide.update(world);
    expect(guide.hint).toBeNull();
    receive(world, 2000, stats({ level: 30 }));
    guide.update(world);
    expect(guide.hint).toEqual({
      id: 'rebirth',
      title: '환생',
      text: '안전 구역에서 `O`를 누르면 환생할 수 있습니다. 1레벨로 돌아가는 대신 힘 하나를 영영 얻습니다. 급하지 않습니다.',
    });
    receive(world, 3000, boons({ slots: 1 }), stats());
    guide.update(world);
    expect(guide.hint).toBeNull();
  });

  it('30레벨에는 환생 횟수에 맞는 다음 땅을 알리고, 거기 닿으면 끝난다', () => {
    const [first, second] = ZONES.filter(({ rebirths }) => rebirths !== undefined);
    const world = worldWith(Katana, stats({ level: 29 }), { type: 'Inventory', items });
    const guide = new Guide();
    const hintAt = (level: number, rebirths: number) => {
      receive(world, 2000, boons({ speed: rebirths }), stats({ level }));
      guide.update(world);
      return guide.hint?.text;
    };
    const map = '어디인지는 지도(`M`)에 있습니다.';
    hintAt(30, 0);
    guide.dismiss();
    expect(hintAt(30, 0)).toBe(`다음은 ${first!.realm}입니다. 환생 ${first!.rebirths}번부터 권합니다. ${map}`);
    expect(hintAt(29, second!.rebirths!)).toBeUndefined();
    expect(hintAt(30, second!.rebirths!)).toBe(`이제 ${second!.realm} ${second!.name}에서 싸울 만합니다. ${map}`);
    const [left, top] = second!.rects[0]!;
    world.me.teleport(left, top);
    expect(hintAt(30, second!.rebirths!)).toBeUndefined();
    world.me.teleport(TOWN.x, TOWN.y);
    expect(hintAt(30, second!.rebirths!)).toBeUndefined();
  });

  it('환생한 사람에게는 걷기, 싸우기, 다른 무기처럼 이미 아는 것을 알리지 않는다', () => {
    const rich = stats({ gold: 500, hp_potion: 5 });
    const world = worldWith(Katana, rich, boons({ slots: 1 }), holding(Katana, robe));
    world.me.teleport(TOWN.x, TOWN.y);
    const guide = new Guide();
    guide.update(world);
    expect(guide.hint).toBeNull();
    const bow = { item: weaponItem(Bow), plus: 0, slot: Slot.Bag };
    receive(world, 2000, holding(Katana, robe, bow));
    guide.update(world);
    expect(guide.hint).toBeNull();
  });

  it('첫 삶에서 끝났거나 닫은 옷 입기도 환생하면 다시 알린다', () => {
    const cloth = stack('cotton_robe', Slot.Bag);
    const world = worldWith(Katana, stats({ level: 9 }), holding(Katana, cloth));
    const guide = new Guide();
    guide.update(world);
    expect(guide.hint?.id).toBe('wear_armor');
    guide.dismiss();
    guide.update(world);
    expect(guide.hint).toBeNull();
    receive(world, 2000, boons({ slots: 1 }), stats());
    guide.update(world);
    expect(guide.hint?.id).toBe('wear_armor');
  });
});
