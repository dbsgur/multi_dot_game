import { describe, expect, it } from 'vitest';
import { Dir } from '../net/protocol';
import { HeldKeys } from './held-keys';

describe('HeldKeys', () => {
  it('마지막에 누른 방향으로 가고, 떼면 먼저 누른 방향으로 돌아간다', () => {
    const keys = new HeldKeys();
    keys.press('KeyD', 1000);
    keys.press('ArrowUp', 1000);
    expect(keys.dir(1010)).toBe(Dir.Up);
    keys.release('ArrowUp');
    expect(keys.dir(1010)).toBe(Dir.Right);
  });

  it('짧게 눌렀다 떼도 한 칸은 간다', () => {
    const keys = new HeldKeys();
    keys.press('KeyS', 1000);
    keys.release('KeyS');
    expect(keys.dir(1010)).toBe(Dir.Down);
    expect(keys.dir(2000)).toBeNull();
    keys.consumeTap();
    expect(keys.dir(1010)).toBeNull();
  });

  it('키 반복 입력은 짧게 누른 것으로 치지 않는다', () => {
    const keys = new HeldKeys();
    keys.press('KeyS', 1000);
    keys.consumeTap();
    keys.press('KeyS', 1000);
    keys.release('KeyS');
    expect(keys.dir(1010)).toBeNull();
  });

  it('이동 키가 아니면 받지 않고, 창을 벗어나면 모두 뗀 것으로 본다', () => {
    const keys = new HeldKeys();
    expect(keys.press('KeyE', 1000)).toBe(false);
    keys.press('KeyA', 1000);
    keys.clear();
    expect(keys.dir(1010)).toBeNull();
  });
});
