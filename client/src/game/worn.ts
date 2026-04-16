import { ITEMS } from './data';
import { startingWeapon } from './rebirth';

/** 겉으로 보이는 장비의 item id. 갑옷과 장신구는 끼지 않았으면 0이다. */
export interface Worn {
  weapon: number;
  armor: number;
  accessory: number;
}

const slotOf = (item: number) => ITEMS.get(item)?.slot;

/**
 * 그릴 수 있는 것으로 고친다. 무기가 아닌 것을 들었다고 오면 첫 무기를 든 것으로,
 * 갑옷이나 장신구가 아닌 것은 끼지 않은 것으로 본다. 접속하자마자는 가방을 받기 전이라 무기가 0이다.
 */
export function shownGear({ weapon, armor, accessory }: Worn): Worn {
  return {
    weapon: slotOf(weapon) === 'weapon' ? weapon : startingWeapon(1).id,
    armor: slotOf(armor) === 'armor' ? armor : 0,
    accessory: slotOf(accessory) === 'accessory' ? accessory : 0,
  };
}

/** 새 캐릭터가 `kind`번 무기를 골랐을 때 처음 받는 장비. */
export function starterGear(kind: number): Worn {
  return { weapon: startingWeapon(kind).id, armor: 0, accessory: 0 };
}

/** `item`을 끼면 보일 것. 끼는 자리는 장비의 종류가 정하고, 무기는 손에 든다. */
export function gearWith(worn: Worn, item: number): Worn {
  const slot = slotOf(item);
  return slot === 'weapon' || slot === 'armor' || slot === 'accessory' ? { ...worn, [slot]: item } : worn;
}
