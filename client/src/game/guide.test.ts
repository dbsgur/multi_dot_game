import { describe, expect, it } from 'vitest';
import { Guide } from './guide';
import { receive, stats, worldWith } from './testing';

const SWORDSMAN = 0;

describe('처음 온 사람의 도움말', () => {
  it('걷기, 마을 나가기, 싸우기를 차례로 알려 주고 첫 경험치를 얻으면 끝난다', () => {
    const world = worldWith(SWORDSMAN);
    world.me.teleport(128, 128);
    const guide = new Guide();
    const lesson = () => {
      guide.update(world);
      return guide.lesson;
    };
    expect(lesson()).toBe('walk');
    world.me.teleport(130, 129);
    expect(lesson()).toBe('leave_town');
    world.me.teleport(152, 128);
    expect(lesson()).toBe('attack');
    world.me.teleport(128, 128);
    expect(lesson()).toBe('leave_town');
    world.me.teleport(152, 128);
    lesson();
    receive(world, 2000, stats({ exp: 11 }));
    expect(lesson()).toBeNull();
    receive(world, 3000, stats({ exp: 0, level: 2 }));
    expect(lesson()).toBeNull();
  });

  it('해 본 사람에게는 보이지 않는다', () => {
    const world = worldWith(SWORDSMAN, stats({ exp: 5 }));
    const guide = new Guide();
    guide.update(world);
    receive(world, 2000, stats({ exp: 0 }));
    guide.update(world);
    expect(guide.lesson).toBeNull();
  });
});
