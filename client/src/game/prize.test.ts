import { describe, expect, it } from 'vitest';
import type { ServerMsg } from '../net/protocol';
import { BOSS, ITEMS, MONSTERS } from './data';
import { bossPrize, raresIn } from './prize';

const reward = (exp: number, gold: number): ServerMsg => ({ type: 'Reward', exp, gold, help: false });
const katana = [...ITEMS.values()].find(({ name }) => name === '서리 카타나')!;
const loot: ServerMsg = { type: 'Loot', uid: 9, item: katana.id };

it('희귀 장비는 새로 얻은 것만 센다', () => {
  const [ring, scale] = [62, 65];
  const held: ServerMsg = { type: 'Inventory', items: [{ uid: 1, item: ring, plus: 0, slot: 0 }] };
  const found = raresIn([held, loot, { type: 'Loot', uid: 10, item: scale }]);
  expect(found.map(({ name }) => name)).toEqual(['이무기 비늘']);
});

describe('보스를 쓰러뜨리고 받은 것', () => {
  it('경험치, 골드, 장비를 한 줄로 적는다', () => {
    expect(bossPrize([reward(3920, 2800), loot])).toBe('+3920 경험치  +2800 골드  서리 카타나');
  });

  it('최고 레벨은 경험치를 받지 않으므로 적지 않는다', () => {
    expect(bossPrize([reward(0, 3000), loot])).toBe('+3000 골드  서리 카타나');
  });

  it('같은 순간에 잡은 일반 몬스터의 보상과 섞지 않는다', () => {
    expect(bossPrize([reward(89, 40), loot])).toBeNull();
    expect(bossPrize([reward(89, 40), reward(95, 100)])).toBe('+95 경험치  +100 골드');
  });

  it('일반 몬스터의 골드는 보스가 1레벨에게 주는 것보다도 적다', () => {
    const richest = Math.max(
      ...[...MONSTERS.values()].flatMap(({ id, level }) => (id === BOSS.id ? [] : [level * 2])),
    );
    expect(richest).toBeLessThan(BOSS.reward_gold_per_level);
  });

  it('함께 싸웠어도 보상을 받지 못했거나 보스가 떠났으면 없다', () => {
    expect(bossPrize([{ type: 'Death', id: 50 }])).toBeNull();
  });
});
