import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { GearLock } from './gear-lock';

const onChange = vi.fn();
let lock: GearLock;

beforeEach(() => {
  vi.useFakeTimers();
  lock = new GearLock(onChange);
});
afterEach(() => {
  vi.useRealTimers();
  onChange.mockClear();
});

it('보내면 잠그고, 답이 와도 두 번 누르기가 지나갈 때까지는 풀지 않는다', () => {
  expect(lock.locked).toBe(false);
  lock.asked();
  expect(lock).toMatchObject({ locked: true, waiting: true });
  vi.advanceTimersByTime(100);
  lock.answered();
  expect(lock).toMatchObject({ locked: true, waiting: false });
  vi.advanceTimersByTime(399);
  expect(lock.locked).toBe(true);
  vi.advanceTimersByTime(1);
  expect(lock.locked).toBe(false);
  // 잠글 때와 풀 때 한 번씩 다시 그린다.
  expect(onChange).toHaveBeenCalledTimes(2);
});

it('답이 늦으면 오자마자 푼다', () => {
  lock.asked();
  vi.advanceTimersByTime(1200);
  expect(lock.locked).toBe(true);
  lock.answered();
  vi.advanceTimersByTime(0);
  expect(lock.locked).toBe(false);
});

it('접속이 끊겨 답이 오지 않아도 2초 뒤에는 푼다', () => {
  lock.asked();
  vi.advanceTimersByTime(2000);
  expect(lock).toMatchObject({ locked: false, waiting: false });
});

it('묻지 않았을 때 온 가방 소식에는 아무 일도 하지 않는다', () => {
  lock.answered();
  vi.advanceTimersByTime(5000);
  expect(lock.locked).toBe(false);
  expect(onChange).not.toHaveBeenCalled();
});
