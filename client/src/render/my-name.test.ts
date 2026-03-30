import { describe, expect, it } from 'vitest';
import { FIELD, Weapon, inkRabbit, receive, visitor, worldWith } from '../game/testing';
import type { ServerMsg } from '../net/protocol';
import { showsMyName } from './my-name';

describe('내 이름', () => {
  /** 2000에 한 대 때리고 곧바로 본 것. */
  const shown = (...msgs: ServerMsg[]) => {
    const world = worldWith(Weapon.Katana, ...msgs);
    world.swing(world.self!, 0, 2000);
    return showsMyName(world, 2100);
  };

  it('싸우는 3초 동안 감췄다가 다시 보인다', () => {
    const world = worldWith(Weapon.Katana);
    expect(showsMyName(world, 1500)).toBe(true);
    world.swing(world.self!, 0, 2000);
    expect([2000, 4990, 5000].map((now) => showsMyName(world, now))).toEqual([false, false, true]);
  });

  it('1칸 안에 다른 사람이 둘 이상이면 싸우는 중에도 보인다', () => {
    expect(shown(visitor(8, 1))).toBe(false);
    expect(shown(visitor(8, 1), visitor(9, 0))).toBe(true);
    expect(shown(visitor(8, 1), visitor(9, 2))).toBe(false);
    // 몬스터는 세지 않는다.
    expect(shown(visitor(8, 1), inkRabbit(20, 1), inkRabbit(21, 0, 1))).toBe(false);
  });

  it('사람들이 흩어지거나 내가 비켜서면 다시 감춘다', () => {
    const world = worldWith(Weapon.Katana, visitor(8, 1), visitor(9, -1));
    world.swing(world.self!, 0, 2000);
    expect(showsMyName(world, 2100)).toBe(true);
    receive(world, 2200, { type: 'Leave', ids: [9] });
    expect(showsMyName(world, 2200)).toBe(false);
    receive(world, 2300, visitor(9, -1));
    world.me.teleport(FIELD.x + 5, FIELD.y);
    expect(showsMyName(world, 2300)).toBe(false);
  });
});
