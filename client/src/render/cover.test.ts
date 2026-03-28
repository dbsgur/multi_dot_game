import { describe, expect, it } from 'vitest';
import { Fade, covers, overlaps } from './cover';

const BOSS = { width: 64, height: 64 };
const boss = { x: 228, y: 236 };
const at = (dx: number, dy: number) => covers(boss, BOSS, { x: boss.x + dx, y: boss.y + dy });

describe('보스가 나를 가리는지', () => {
  it('보스 위쪽 세 칸은 가려지고 네 칸 위는 그림이 닿지 않는다', () => {
    expect([-1, -2, -3, -4].map((dy) => at(0, dy))).toEqual([true, true, true, false]);
  });

  it('옆으로는 그림의 너비까지만 가려진다', () => {
    expect([-3, -2, -1, 1, 2, 3].map((dx) => at(dx, -1))).toEqual([false, true, true, true, true, false]);
  });

  it('너비가 세 칸을 조금 넘어도 두 칸 옆에 선 나는 가리지 않는다', () => {
    const wide = { width: 50, height: 34 };
    const aside = [0, 1, 2].map((dx) => covers({ x: 10 + dx, y: 11 }, wide, { x: 10, y: 10 }));
    expect(aside).toEqual([true, true, false]);
  });

  it('같은 칸과 아래쪽에서는 내가 앞에 그려지므로 가려지지 않는다', () => {
    expect([0, 1, 2].map((dy) => at(0, dy))).toEqual([false, false, false]);
  });

  it('걷는 동안에도 지금 그려지는 자리로 잰다', () => {
    expect([at(0, -3.9), at(0, -4)]).toEqual([true, false]);
  });
});

describe('두 사람의 그림이 포개지는지', () => {
  it('같은 칸이면 포개지고, 옆 칸으로 반 넘게 가면 떨어진다', () => {
    const me = { x: 10, y: 10 };
    const seen = [[10, 10], [10.4, 10], [10.6, 10], [10, 9], [11, 10]].map(([x, y]) => overlaps({ x: x!, y: y! }, me));
    expect(seen).toEqual([true, true, false, false, false]);
  });
});

describe('Fade', () => {
  it('0.15초에 걸쳐 바뀌고 되돌아간다', () => {
    const fade = new Fade();
    const values = [];
    for (const [on, now] of [[false, 0], [true, 75], [true, 150], [true, 900], [false, 930]] as const) {
      fade.toward(on, now);
      values.push(fade.value);
    }
    expect(values).toEqual([0, 0.5, 1, 1, 0.8]);
  });

  it('처음 나타날 때는 기다리지 않는다', () => {
    const fade = new Fade();
    fade.toward(true, 1000);
    expect(fade.value).toBe(1);
  });
});
