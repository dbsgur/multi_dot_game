import { describe, expect, it } from 'vitest';
import { Slot } from '../net/protocol';
import {
  bagOf,
  isBagFull,
  isPrecious,
  rivalOf,
  statLines,
  supportOf,
  titleOf,
  upgradeOf,
} from './gear';
import { ITEMS } from './data';
import type { ItemStack } from './world';

/** 무기 item id는 `(종류 − 1) × 6 + (단계 − 1) × 2 + 등급 + 1`. */
const weapon = (kind: number, tier = 1, grade = 0) => (kind - 1) * 6 + (tier - 1) * 2 + grade + 1;
const [GLAIVE, KATANA, ORB, BEADS] = [1, 2, 8, 9] as const;
const COTTON = 55;
const RING = 62;
const NO_FOCUS = Array<number>(9).fill(0);

let uid = 0;
const stack = (item: number, slot: number = Slot.Bag, plus = 0): ItemStack => ({
  uid: ++uid, item, plus, slot,
});

describe('가방', () => {
  it('낀 장비는 칸을 차지하지 않는다', () => {
    const items = [stack(weapon(GLAIVE), Slot.Main), ...Array.from({ length: 29 }, () => stack(COTTON))];
    expect(bagOf(items)).toHaveLength(29);
    expect(isBagFull(items)).toBe(false);
    expect(isBagFull([...items, stack(COTTON)])).toBe(true);
  });

  it('데이터에 없는 장비는 보이지 않는다', () => {
    expect(bagOf([stack(200)])).toEqual([]);
    expect(titleOf(stack(200))).toBe('');
  });
});

describe('낀 것과 비교하기', () => {
  it('무기는 같은 종류를 끼고 있으면 예비 칸이라도 그것과 비교한다', () => {
    const main = stack(weapon(GLAIVE), Slot.Main);
    const spare = stack(weapon(ORB), Slot.Spare);
    const items = [main, spare];
    expect(rivalOf(items, stack(weapon(ORB, 1, 1)))).toBe(spare);
    expect(rivalOf(items, stack(weapon(GLAIVE, 1, 1)))).toBe(main);
    expect(rivalOf(items, stack(weapon(KATANA)))).toBe(main);
  });

  it('차이는 강화까지 더한 숫자로 센다', () => {
    const items = [stack(weapon(GLAIVE), Slot.Main, 3)];
    // 나무 언월도 +3은 4 + 3, 무쇠 언월도는 7.
    expect(statLines(items, stack(weapon(GLAIVE, 1, 1)), NO_FOCUS)).toEqual([
      { label: '공격력', value: 7, diff: 0, unit: '' },
    ]);
  });

  it('빈 칸이면 늘어나는 만큼을 모두 차이로 보이고, 낀 것끼리는 비교하지 않는다', () => {
    const robe = stack(COTTON);
    expect(statLines([robe], robe, NO_FOCUS).map(({ diff }) => diff)).toEqual([3, 10]);
    const worn = { ...robe, slot: Slot.Armor };
    expect(statLines([worn], worn, NO_FOCUS).map(({ diff }) => diff)).toEqual([null, null]);
  });

  it('바꾸면 없어지는 능력치도 보인다', () => {
    const items = [stack(RING, Slot.Accessory)];
    const lines = statLines(items, stack(61), NO_FOCUS);
    expect(lines).toContainEqual({ label: '마력', value: 0, diff: -20, unit: '' });
  });
});

describe('오브와 염주의 첫 스킬', () => {
  it('전념과 공격력만큼 세진다', () => {
    const focus = NO_FOCUS.with(ORB - 1, 3);
    const frost = ITEMS.get(weapon(ORB, 3))!;
    // 0.2 × (1 + 0.15 × 3 + 0.01 × 공격력)
    const percent = Math.round(200 * (1 + 0.45 + 0.01 * frost.atk)) / 10;
    expect(supportOf(frost, 0, focus)).toEqual({ name: '고양', percent });
    expect(supportOf(frost, 0, NO_FOCUS)!.percent).toBeLessThan(percent);
  });

  it('다른 무기에는 없다', () => {
    expect(supportOf(ITEMS.get(weapon(GLAIVE))!, 0, NO_FOCUS)).toBeNull();
    expect(supportOf(ITEMS.get(COTTON)!, 0, NO_FOCUS)).toBeNull();
  });
});

describe('강화', () => {
  it('누르기 전에 성공했을 때의 숫자와 확률, 비용을 안다', () => {
    // 공격력 4는 강화마다 1씩 오른다.
    expect(upgradeOf(stack(weapon(GLAIVE), Slot.Main, 3), NO_FOCUS)).toEqual({
      cost: 120,
      chance: 0.8,
      changes: [{ label: '공격력', from: '7', to: '8' }],
    });
  });

  it('염주는 치유의 세기도 함께 보인다', () => {
    const { changes } = upgradeOf(stack(weapon(BEADS)), NO_FOCUS)!;
    expect(changes.at(-1)).toMatchObject({ label: '치유의 손길', from: expect.stringMatching(/^\d+\.\d%$/) });
  });

  it('+10이면 더 할 수 없다', () => {
    expect(upgradeOf(stack(weapon(GLAIVE), Slot.Main, 10), NO_FOCUS)).toBeNull();
  });
});

it('강화한 것과 희귀는 팔기 전에 한 번 더 묻는다', () => {
  expect(isPrecious(stack(COTTON))).toBe(false);
  expect(isPrecious(stack(COTTON, Slot.Bag, 1))).toBe(true);
  expect(isPrecious(stack(RING))).toBe(true);
});
