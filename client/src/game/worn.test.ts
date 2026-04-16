import { describe, expect, it } from 'vitest';
import { ITEMS } from './data';
import { weaponItem } from './testing';
import { gearWith, shownGear, starterGear } from './worn';

const idOf = (slot: string) => [...ITEMS.values()].find((item) => item.slot === slot)!.id;
const [ARMOR, ACCESSORY] = [idOf('armor'), idOf('accessory')];

describe('겉으로 보이는 장비', () => {
  it('새 캐릭터는 고른 종류의 첫 무기만 든다', () => {
    expect(starterGear(2)).toEqual({ weapon: weaponItem(2), armor: 0, accessory: 0 });
  });

  it('제자리에 낀 것은 그대로 보인다', () => {
    const worn = { weapon: weaponItem(6), armor: ARMOR, accessory: ACCESSORY };
    expect(shownGear(worn)).toEqual(worn);
  });

  it('무기가 아닌 것을 들었으면 첫 무기로, 제자리가 아닌 갑옷과 장신구는 끼지 않은 것으로 본다', () => {
    const first = starterGear(1);
    expect(shownGear({ weapon: 0, armor: 0, accessory: 0 })).toEqual(first);
    expect(shownGear({ weapon: ARMOR, armor: ACCESSORY, accessory: ARMOR })).toEqual(first);
    expect(shownGear({ weapon: 255, armor: 255, accessory: 255 })).toEqual(first);
  });

  it('장비를 끼면 그 종류의 자리만 바뀐다', () => {
    const worn = starterGear(2);
    expect(gearWith(worn, ARMOR)).toEqual({ ...worn, armor: ARMOR });
    expect(gearWith(worn, ACCESSORY)).toEqual({ ...worn, accessory: ACCESSORY });
    expect(gearWith(worn, weaponItem(7))).toEqual({ ...worn, weapon: weaponItem(7) });
    expect(gearWith(worn, 255)).toEqual(worn);
  });
});
