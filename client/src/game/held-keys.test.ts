import { describe, expect, it } from 'vitest';
import { Dir } from '../net/protocol';
import { HeldAttack, HeldKeys } from './held-keys';
import { Predictor } from './predictor';

/** `downMs` 동안 오른쪽 키를 누른 사람이 1초 뒤까지 걸은 칸 수. */
function tilesFor(stepMs: number, downMs: number): number {
  const keys = new HeldKeys();
  const me = new Predictor(() => true);
  me.stepMs = stepMs;
  me.spawn(5, 5, Dir.Down);
  keys.press('ArrowRight', 1000);
  for (let now = 1000; now < 2000; now += 10) {
    if (now >= 1000 + downMs) keys.release('ArrowRight');
    const dir = keys.dir(now);
    const step = dir === null ? null : me.step(dir, now);
    if (!step) continue;
    keys.consumeTap();
    me.ack(step.seq, me.x, me.y, true, now);
  }
  return me.x - 5;
}

describe('HeldKeys', () => {
  it('마지막에 누른 방향으로 가고, 떼면 먼저 누른 방향으로 돌아간다', () => {
    const keys = new HeldKeys();
    keys.press('ArrowRight', 1000);
    keys.press('ArrowUp', 1000);
    expect(keys.dir(1010)).toBe(Dir.Up);
    keys.release('ArrowUp');
    expect(keys.dir(1010)).toBe(Dir.Right);
  });

  it('짧게 눌렀다 떼도 한 칸은 간다', () => {
    const keys = new HeldKeys();
    keys.press('ArrowDown', 1000);
    keys.release('ArrowDown');
    expect(keys.dir(1010)).toBe(Dir.Down);
    expect(keys.dir(2000)).toBeNull();
    keys.consumeTap();
    expect(keys.dir(1010)).toBeNull();
  });

  it.each([300, 200, 150, 100, 75])('한 칸이 %ims여도 한 번 짧게 누르면 한 칸만 간다', (stepMs) => {
    for (const downMs of [0, 60, 120, 170]) expect(tilesFor(stepMs, downMs), `${downMs}ms`).toBe(1);
  });

  it('누르고 있으면 빨라진 만큼 더 간다', () => {
    expect([300, 200, 150, 100, 75].map((stepMs) => tilesFor(stepMs, 600))).toEqual([2, 3, 4, 6, 7]);
  });

  it('두 번 짧게 누르면 두 칸을 간다', () => {
    const keys = new HeldKeys();
    const tap = (now: number) => {
      keys.press('ArrowRight', now);
      keys.release('ArrowRight');
      return keys.dir(now + 10);
    };
    expect(tap(1000)).toBe(Dir.Right);
    keys.consumeTap();
    expect(tap(1100)).toBe(Dir.Right);
  });

  it('키 반복 입력은 짧게 누른 것으로 치지 않는다', () => {
    const keys = new HeldKeys();
    keys.press('ArrowDown', 1000);
    keys.consumeTap();
    keys.press('ArrowDown', 1000);
    keys.release('ArrowDown');
    expect(keys.dir(1010)).toBeNull();
  });

  it('이동 키가 아니면 받지 않고, 창을 벗어나면 모두 뗀 것으로 본다', () => {
    const keys = new HeldKeys();
    expect(keys.press('KeyE', 1000)).toBe(false);
    keys.press('ArrowLeft', 1000);
    keys.clear();
    expect(keys.dir(1010)).toBeNull();
  });
});

describe('HeldAttack', () => {
  it('자판과 화면 단추 중 하나라도 누르고 있으면 계속 때린다', () => {
    const attack = new HeldAttack();
    expect(attack.press('Space', 1000)).toBe(true);
    expect(attack.press('Space', 1500)).toBe(false);
    attack.press('button', 1500);
    attack.release('Space');
    expect(attack.isHeld).toBe(true);
    attack.consumeTap();
    expect(attack.wants(9000)).toBe(true);
    attack.release('button');
    expect(attack.wants(9000)).toBe(false);
  });

  it('짧게 누르면 스킬 뒤에 쉬는 시간만큼 한 번을 기억한다', () => {
    const attack = new HeldAttack();
    attack.press('Space', 1000);
    attack.release('Space');
    expect(attack.isHeld).toBe(false);
    expect(attack.wants(1690)).toBe(true);
    expect(attack.wants(1710)).toBe(false);
    attack.press('Space', 2000);
    attack.release('Space');
    attack.consumeTap();
    expect(attack.wants(2010)).toBe(false);
  });
});
