import { describe, expect, it } from 'vitest';
import { Dir } from '../net/protocol';
import { RemoteMotion, walkingGait } from './remote-motion';
import { TickClock } from './tick-clock';

const STEP = 300;
const EXACT = { stepMs: STEP, slackMs: 0 };
const PLAYER = walkingGait(STEP);
const at = (tick: number) => tick * 100;

describe('RemoteMotion', () => {
  it('받은 칸까지 0.3초 동안 걸어간다', () => {
    const motion = new RemoteMotion(0, 5, 5, Dir.Down, EXACT);
    motion.push(10, 6, 5, Dir.Right, at(10), at(9));
    expect(motion.sample(at(10))).toMatchObject({ x: 5, y: 5, dir: Dir.Right, frame: 2 });
    expect(motion.sample(at(10) + 75).frame).toBe(2);
    expect(motion.sample(at(10) + 150).x).toBeCloseTo(5.5);
    expect(motion.sample(at(13))).toMatchObject({ x: 6, y: 5, dir: Dir.Right, frame: 0 });
  });

  it('늦게 온 옛 틱은 버린다', () => {
    const motion = new RemoteMotion(5, 5, 5, Dir.Down, EXACT);
    motion.push(8, 6, 5, Dir.Right, at(8), at(8));
    motion.push(8, 9, 9, Dir.Up, at(8), at(8));
    motion.push(4, 1, 1, Dir.Up, at(4), at(8));
    expect(motion.sample(at(20))).toMatchObject({ x: 6, y: 5, dir: Dir.Right });
  });

  it('데이터그램이 사라져 두 칸 떨어져도 끊기지 않고 따라간다', () => {
    const motion = new RemoteMotion(0, 0, 0, Dir.Right, EXACT);
    motion.push(3, 1, 0, Dir.Right, at(3), at(3));
    motion.push(9, 3, 0, Dir.Right, at(9), at(9));
    let previous = motion.sample(at(3)).x;
    for (let now = at(3); now <= at(13); now += 16) {
      const { x } = motion.sample(now);
      expect(x).toBeGreaterThanOrEqual(previous);
      expect(x - previous).toBeLessThan(0.2);
      previous = x;
    }
    expect(previous).toBeCloseTo(3);
  });

  it('멀리 떨어진 갱신과 순간이동은 바로 옮긴다', () => {
    const motion = new RemoteMotion(0, 0, 0, Dir.Down, EXACT);
    motion.push(3, 30, 0, Dir.Right, at(3), at(3));
    expect(motion.sample(at(3)).x).toBe(30);
    motion.teleport(5, 100, 100);
    expect(motion.sample(at(5))).toMatchObject({ x: 100, y: 100 });
    motion.push(5, 31, 0, Dir.Right, at(5), at(5));
    expect(motion.sample(at(9)).x).toBe(100);
  });

  it('탭이 뒤에 있는 동안 쌓인 움직임을 다시 재생하지 않는다', () => {
    const motion = new RemoteMotion(0, 0, 0, Dir.Right, EXACT);
    motion.sample(0);
    for (let i = 1; i <= 100; i++) {
      motion.push(i * 3, i % 50, 0, Dir.Right, at(i * 3), at(i * 3));
    }
    motion.push(303, 1, 0, Dir.Right, at(303), at(303));
    expect(motion.sample(at(306))).toMatchObject({ x: 1, y: 0, dir: Dir.Right, frame: 0 });
  });

  it('쉬지 않고 오래 걸어도 밀리지 않는다', () => {
    const motion = new RemoteMotion(0, 0, 0, Dir.Right, PLAYER);
    for (let i = 1; i <= 100; i++) motion.push(i * 3, i, 0, Dir.Right, at(i * 3), at(i * 3));
    expect(motion.sample(at(303) + 100).x).toBe(100);
  });

  it('틱으로 나누어떨어지지 않는 걸음은 여유를 반 틱 더 둔다', () => {
    expect([300, 200, 150, 100, 75].map(walkingGait)).toEqual([
      { stepMs: 300, slackMs: 100, strides: 1 }, { stepMs: 200, slackMs: 100, strides: 1 },
      { stepMs: 150, slackMs: 150, strides: 1 }, { stepMs: 100, slackMs: 100, strides: 1 },
      { stepMs: 75, slackMs: 150, strides: 2 },
    ]);
  });

  it('한 틱에 두 칸을 온 빠른 걸음은 두 칸 걷는 시간에 걸쳐 간다', () => {
    const motion = new RemoteMotion(0, 0, 0, Dir.Right, { stepMs: 75, slackMs: 0, strides: 2 });
    motion.push(3, 2, 0, Dir.Right, at(3), at(3));
    expect(motion.sample(at(3) + 75).x).toBeCloseTo(1);
    expect(motion.sample(at(3) + 150)).toMatchObject({ x: 2, y: 0, walking: false });
  });

  it('한 틱에 모퉁이를 돌았으면 꺾이는 칸을 거쳐 간다', () => {
    const motion = new RemoteMotion(0, 0, 0, Dir.Right, { stepMs: 75, slackMs: 0, strides: 2 });
    motion.push(3, 1, 1, Dir.Down, at(3), at(3));
    expect(motion.sample(at(3) + 37)).toMatchObject({ y: 0, dir: Dir.Right });
    const turn = motion.sample(at(3) + 75);
    expect([turn.x, turn.y]).toEqual([1, 0]);
    const down = motion.sample(at(3) + 112);
    expect([down.x, down.dir]).toEqual([1, Dir.Down]);
    expect(down.y).toBeGreaterThan(0.4);
    expect(motion.sample(at(3) + 150)).toMatchObject({ x: 1, y: 1 });
  });

  it('한 틱에 한 칸만 가는 것은 멀리 밀려도 한 칸 시간에 간다', () => {
    const motion = new RemoteMotion(0, 0, 0, Dir.Right, EXACT);
    motion.push(3, 3, 0, Dir.Right, at(3), at(3));
    expect(motion.sample(at(3) + STEP).x).toBe(3);
  });

  describe('걷는 속도가 일정하다', () => {
    const JITTER = [0, 45, 10, 60, 5, 30, 55, 0, 20, 60];
    it.each([
      ['도착 시각이 60ms까지 흔들릴 때', 300, [3], JITTER],
      ['서버가 걸음을 한 틱 늦게, 다음을 한 틱 빨리 처리할 때', 300, [3, 4, 2, 3, 3, 4, 2, 4, 2], [0]],
      ['둘이 겹칠 때', 300, [4, 2, 3, 4, 2, 3, 3], JITTER],
      ['한 칸이 200ms일 때', 200, [2], JITTER],
      ['한 칸이 150ms라 한 틱과 두 틱을 번갈아 올 때', 150, [1, 2], JITTER],
      ['한 칸이 100ms라 틱마다 올 때', 100, [1], JITTER],
      ['한 칸이 75ms라 세 틱에 한 번은 두 칸을 올 때', 75, [1], JITTER, [1, 1, 2]],
    ] as [string, number, number[], number[], number[]?][])('%s', (_, stepMs, gaps, jitter, tiles = [1]) => {
      const clock = new TickClock();
      const motion = new RemoteMotion(0, 0, 0, Dir.Right, walkingGait(stepMs));
      let [tick, walked] = [0, 0];
      const arrivals: { tick: number; x: number; now: number }[] = [];
      for (let i = 0; walked < 40; i++) {
        tick += gaps[i % gaps.length]!;
        walked += tiles[i % tiles.length]!;
        arrivals.push({ tick, x: walked, now: 5000 + at(tick) + jitter[i % jitter.length]! });
      }
      clock.observe(0, 5000);
      const speeds: number[] = [];
      let previous = 0;
      // 걸음이 모두 도착하기 전까지만 본다.
      for (let now = 5000; now < 5000 + (40 * stepMs * 23) / 24; now += 16) {
        while (arrivals[0] && arrivals[0].now <= now) {
          const { tick: moved, x, now: arrived } = arrivals.shift()!;
          clock.observe(moved, arrived);
          motion.push(moved, x, 0, Dir.Right, clock.timeOf(moved), arrived);
        }
        const { x } = motion.sample(now);
        if (now > 5000 + at(8)) speeds.push(((x - previous) / 16) * stepMs);
        previous = x;
      }
      expect(Math.min(...speeds)).toBeGreaterThan(0.7);
      expect(Math.max(...speeds)).toBeLessThan(1.4);
    });
  });
});

describe('TickClock', () => {
  it('서버가 틱을 건너뛰어 크게 밀리면 바로 다시 맞춘다', () => {
    const clock = new TickClock();
    clock.observe(100, 10_000);
    const before = clock.timeOf(101);
    clock.observe(101, 20_100);
    expect(clock.timeOf(101) - before).toBe(10_000);
  });
});
