import { describe, expect, it } from 'vitest';
import { Boon, Slot } from '../net/protocol';
import { ITEMS, SKILLS, WEAPONS, isUltimate, powerOf, skillsOf } from './data';
import { percentText, supportOf, titleOf } from './gear';
import {
  type Boons, NO_BOONS, bagCount, bodyGainText, boonText, boostedAtk, boostedBody, boostedMp, canPick, canShorten, cooldownOf, gainText, gearAfter,
  mostFocused, mpGainText, openSlots, overflowOf, pickedBetween, rebirthsOf, stepMsOf, tagText, whyNotReborn, withBoon,
} from './rebirth';
import { Weapon } from './testing';
import type { ItemStack } from './world';

const { Katana, Orb, Bow } = Weapon;
const idOf = (name: string) => [...ITEMS.values()].find((item) => item.name === name)!.id;
const COTTON = idOf('무명옷');

/** 적은 차례대로 번호를 붙인다. */
function having(...stacks: [name: string, plus: number, slot: number][]): ItemStack[] {
  return stacks.map(([name, plus, slot], i) => ({ uid: i + 1, item: idOf(name), plus, slot }));
}
/** 가방에 무명옷을 `count`벌 더 넣는다. */
function filled(items: ItemStack[], count: number): ItemStack[] {
  const more = Array.from({ length: count }, (_, i) => ({ uid: 100 + i, item: COTTON, plus: 0, slot: Slot.Bag }));
  return [...items, ...more];
}
const counted = (key: 'cooldowns' | 'powers', kind: number, count: number): Boons => ({
  ...NO_BOONS, [key]: NO_BOONS[key].with(kind - 1, count),
});
const wornIn = (items: readonly ItemStack[]) =>
  items.filter(({ slot }) => slot !== Slot.Bag).map((stack) => [stack.slot, titleOf(stack)]);

describe('환생한 뒤의 장비', () => {
  const kept = having(
    ['먹구름 카타나', 6, Slot.Main], ['서리 오브', 0, Slot.Spare], ['나무 쌍칼', 0, Slot.Extra],
    ['솜털 갑옷', 0, Slot.Armor], ['이무기 비늘', 0, Slot.Accessory], ['무쇠 카타나', 3, Slot.Bag],
  );

  it('가진 것 가운데 가장 센 1레벨 무기를 들고, 못 끼는 것은 가방으로 간다', () => {
    const items = filled([...kept, { uid: 50, item: idOf('나무 카타나'), plus: 10, slot: Slot.Bag }], 10);
    expect(bagCount(items)).toBe(12);
    const after = gearAfter(items);
    expect(wornIn(after.items)).toEqual([[Slot.Extra, '나무 쌍칼'], [Slot.Main, '나무 카타나 +10']]);
    expect(after).toMatchObject({ isNew: false, hand: { uid: 50, slot: Slot.Main } });
    expect(after.removed).toHaveLength(4);
    expect(bagCount(after.items)).toBe(15);
  });

  it('들 것이 없으면 그 종류의 나무 무기를 새로 받는다', () => {
    const items = filled(kept.filter(({ item }) => item !== idOf('무쇠 카타나')), 12);
    const after = gearAfter(items, 77);
    expect(after).toMatchObject({ isNew: true, hand: { uid: 77, item: idOf('나무 카타나'), plus: 0 } });
    expect(bagCount(after.items)).toBe(16);
  });

  it('손에 있던 약한 무기도 가방으로 가고, 가방은 딱 30칸까지 된다', () => {
    const arms = having(['나무 카타나', 2, Slot.Main], ['나무 카타나', 10, Slot.Spare]);
    const [ok, over] = [gearAfter(filled(arms, 29)), gearAfter(filled(arms, 30))];
    expect(wornIn(ok.items)).toEqual([[Slot.Main, '나무 카타나 +10']]);
    expect([bagCount(ok.items), overflowOf(ok)]).toEqual([30, 0]);
    expect([bagCount(over.items), overflowOf(over)]).toEqual([31, 1]);
  });

  it('똑같이 세면 먼저 얻은 것을 든다', () => {
    const [first, second] = having(['나무 카타나', 4, Slot.Bag], ['나무 카타나', 4, Slot.Bag]);
    const main = { uid: 9, item: idOf('서리 카타나'), plus: 0, slot: Slot.Main };
    expect(gearAfter([second!, first!, main]).hand.uid).toBe(1);
  });

  it('할 수 없는 이유는 레벨, 안전지대, 가방 차례로 하나만 말한다', () => {
    expect(whyNotReborn({ level: 29 }, false, 2)).toBe('30레벨이 되면 환생할 수 있습니다.');
    expect(whyNotReborn({ level: 30 }, false, 2)).toBe('안전 구역 안에서만 환생할 수 있습니다.');
    expect(whyNotReborn({ level: 30 }, true, 2)).toBe('가방을 2칸 더 비워야 환생할 수 있습니다.');
    expect(whyNotReborn({ level: 30 }, true, 0)).toBeNull();
  });
});

describe('은혜의 세기', () => {
  it('공격력은 합친 것에 한 번에 10%씩 더해 곱한다', () => {
    const at = (sum: number, counts: number[]) => counts.map((count) => boostedAtk(sum, count));
    expect(at(15, [0, 1, 2, 10, 30])).toEqual([15, 16, 18, 30, 60]);
    expect(at(142, [0, 1, 2, 10, 30])).toEqual([142, 156, 170, 284, 568]);
    expect(at(142, [4605, 4606, 65_535])).toEqual([65_533, 65_547, 930_739]);
  });

  it('무엇을 골랐든 환생할 때마다 최대 체력과 방어력이 처음의 10%씩 오른다', () => {
    const at = (sum: number) => [0, 1, 2, 10, 1000].map((count) => boostedBody(sum, count));
    expect(at(734)).toEqual([734, 807, 880, 1468, 74_134]);
    expect(at(63)).toEqual([63, 69, 75, 126, 6363]);
    expect([0, 1].map(bodyGainText)).toEqual(['최대 체력과 방어력 +10%', '최대 체력과 방어력 +10% → +20%']);
  });

  it('무엇을 골랐든 환생할 때마다 최대 마력이 처음의 2%씩, 두 배까지 오른다', () => {
    const at = (sum: number) => [0, 1, 2, 25, 49, 50, 51, 1000].map((count) => boostedMp(sum, count));
    expect(at(318)).toEqual([318, 324, 330, 477, 629, 636, 636, 636]);
    expect(at(150)).toEqual([150, 153, 156, 225, 297, 300, 300, 300]);
    expect([0, 1, 49, 50, 1000].map(mpGainText)).toEqual([
      '최대 마력 +2%', '최대 마력 +2% → +4%', '최대 마력 +98% → +100%', null, null,
    ]);
  });

  it('오브는 손에 든 무기의 공격력에도 같은 비율을 곱한다', () => {
    const orb = ITEMS.get(idOf('먹구름 오브'))!;
    expect(powerOf(orb, 8).atk).toBe(50);
    const focus = NO_BOONS.powers.with(Orb - 1, 3);
    const percents = [0, 1, 2, 10].map((count) => {
      const { percent } = supportOf(orb, 8, { focus, powers: counted('powers', Orb, count).powers })!;
      return percentText(percent);
    });
    expect(percents).toEqual(['39.0%', '40.0%', '41.0%', '49.0%']);
  });

  it('재사용은 1초씩 줄어 0초에서 멈춘다', () => {
    const katana = [...SKILLS.values()].filter(({ weapon, order }) => weapon === Katana && order < 8);
    const at = (count: number) => katana.map((skill) => cooldownOf(skill, count) / 1000);
    expect(at(0)).toEqual([4, 6, 8, 11, 22, 16, 11, 28]);
    expect(at(1)).toEqual([3, 5, 7, 10, 21, 15, 10, 27]);
    expect(at(2)).toEqual([2, 4, 6, 9, 20, 14, 9, 26]);
    expect(at(14)).toEqual([0, 0, 0, 0, 8, 2, 0, 14]);
    expect(at(28)).toEqual([0, 0, 0, 0, 0, 0, 0, 0]);
    const shortened = Array.from({ length: 16 }, (_, n) =>
      katana.filter((skill) => cooldownOf(skill, n + 1) < cooldownOf(skill, n)).length,
    );
    expect(shortened).toEqual([8, 8, 8, 8, 7, 7, 6, 6, 5, 5, 5, 3, 3, 3, 3, 3]);
  });

  it('하나도 줄지 않게 되면 더 고를 수 없다. 끝까지 남는 것은 필살기다', () => {
    const most = (kind: number) => {
      let count = 0;
      while (canShorten(kind, count)) count += 1;
      return count;
    };
    const plainMost = (kind: number) =>
      Math.max(...skillsOf(kind).filter((skill) => !isUltimate(skill)).map(({ cooldown_ms }) => cooldown_ms / 1000));
    expect(WEAPONS.map(({ id }) => plainMost(id))).toEqual([28, 28, 28, 30, 28, 28, 28, 32, 30]);
    const ultimates = WEAPONS.map(({ id }) => skillsOf(id).find(isUltimate)!.cooldown_ms / 1000);
    expect(WEAPONS.map(({ id }) => most(id))).toEqual(ultimates);
    expect(ultimates).toEqual([180, 180, 180, 180, 180, 120, 120, 180, 120]);
    expect(canPick(counted('cooldowns', Bow, 119), Boon.Cooldown, Bow)).toBe(true);
    expect(canPick(counted('cooldowns', Bow, 120), Boon.Cooldown, Bow)).toBe(false);
    expect(canPick(counted('cooldowns', Bow, 120), Boon.Cooldown, Katana)).toBe(true);
  });

  it('무기 칸은 일곱 번, 이동은 네 번까지고 공격력은 끝이 없다', () => {
    expect([6, 7].map((slots) => canPick({ ...NO_BOONS, slots }, Boon.Slot, 0))).toEqual([true, false]);
    expect([3, 4].map((speed) => canPick({ ...NO_BOONS, speed }, Boon.Speed, 0))).toEqual([true, false]);
    expect(canPick(counted('powers', Katana, 65_535), Boon.Power, Katana)).toBe(true);
    expect([0, 1, 2, 3, 4].map((speed) => stepMsOf({ ...NO_BOONS, speed }))).toEqual([300, 200, 150, 100, 75]);
    const wide = { ...NO_BOONS, slots: 7 };
    expect(openSlots(wide)).toEqual([1, 2, 5, 6, 7, 8, 9, 10, 11]);
    expect([mostFocused(NO_BOONS), mostFocused(wide)]).toEqual([1, 8]);
  });

  it('환생한 횟수는 고른 은혜를 모두 더한 수이고, 이름 앞에 적는다', () => {
    const boons = { slots: 1, speed: 2, cooldowns: NO_BOONS.cooldowns.with(0, 3), powers: NO_BOONS.powers.with(8, 4) };
    expect(rebirthsOf(boons)).toBe(10);
    expect(tagText({ name: '하늘', rebirths: 10 })).toBe('환생10 하늘');
    expect(tagText({ name: '하늘', rebirths: 0 })).toBe('하늘');
  });
});

describe('은혜를 적는 말', () => {
  /** 두 번 고른 사람이 한 번 더 고를 때. */
  const said = (boon: number, kind: number, before: Boons = NO_BOONS) => {
    const after = withBoon(before, boon, kind);
    expect(pickedBetween(before, after)).toEqual({ boon, kind });
    return [gainText(before, boon, kind), boonText(after, boon, kind)];
  };

  it('고르기 전에는 앞뒤를, 고른 뒤에는 지금까지 합친 값을 적는다', () => {
    expect(said(Boon.Power, Katana, counted('powers', Katana, 2))).toEqual([
      '카타나 공격력 +20% → +30%', '카타나 공격력 +30%',
    ]);
    expect(said(Boon.Cooldown, Katana, counted('cooldowns', Katana, 2))).toEqual([
      '카타나 스킬 재사용 2초 → 3초 감소', '카타나 스킬 재사용 3초 감소',
    ]);
    expect(said(Boon.Slot, 0)).toEqual([
      '무기 칸 2개 → 3개, 함께 전념 1종류 → 2종류', '무기 칸 3개, 함께 전념 2종류',
    ]);
    expect(said(Boon.Speed, 0)).toEqual(['이동 속도 +0% → +50%', '이동 속도 +50%']);
    expect(said(Boon.Speed, 0, { ...NO_BOONS, speed: 1 })).toEqual(['이동 속도 +50% → +100%', '이동 속도 +100%']);
    expect(said(Boon.Speed, 0, { ...NO_BOONS, speed: 3 })).toEqual(['이동 속도 +200% → +300%', '이동 속도 +300%']);
  });

  it('처음 고르는 재사용은 앞의 값을 적지 않는다', () => {
    expect(said(Boon.Cooldown, Orb)[0]).toBe('오브 스킬 재사용 1초 감소');
  });

  it('늘어난 것이 없으면 고른 것도 없다', () => {
    expect(pickedBetween(NO_BOONS, NO_BOONS)).toBeNull();
  });
});
