import { beforeEach, describe, expect, it } from 'vitest';
import { Dir } from '../net/protocol';
import { Predictor, unackedRoom } from './predictor';

/** y가 0이고 x가 40 미만인 한 줄짜리 길. */
const corridor = (x: number, y: number) => y === 0 && x >= 0 && x < 40;

describe('Predictor', () => {
  let me: Predictor;
  beforeEach(() => {
    me = new Predictor(corridor);
    me.spawn(5, 0, Dir.Down);
  });

  it('누르는 즉시 움직이기 시작해 0.3초에 한 칸을 간다', () => {
    expect(me.step(Dir.Right, 1000)).toEqual({ seq: 1, dir: Dir.Right });
    expect(me.pose(1000)).toMatchObject({ x: 5, y: 0, dir: Dir.Right });
    expect(me.pose(1150).x).toBeCloseTo(5.5);
    expect(me.step(Dir.Right, 1299)).toBeNull();
    expect(me.pose(1300)).toMatchObject({ x: 6, frame: 0 });
  });

  it('프레임 경계에 걸려도 이어 걷는 속도가 느려지지 않는다', () => {
    let steps = 0;
    for (let now = 1000; now < 4000; now += 1000 / 60) {
      if (me.step(Dir.Right, now)) {
        steps += 1;
        me.ack(steps, me.x, me.y, true, now);
      }
    }
    expect(steps).toBe(10);
    expect(me.pose(4000).x).toBeCloseTo(15);
  });

  it.each([200, 150, 100, 75])('한 칸이 %ims여도 늦은 답에 뒤로 튀지 않고 그 속도로 걷는다', (stepMs) => {
    me.stepMs = stepMs;
    const answers: { seq: number; x: number; at: number }[] = [];
    let [previous, sent] = [5, 0];
    for (let now = 1000; now < 2800; now += 16) {
      while (answers[0] && answers[0].at <= now) {
        const { seq, x } = answers.shift()!;
        me.ack(seq, x, 0, true, now);
      }
      const step = me.step(Dir.Right, now);
      if (step) {
        sent += 1;
        answers.push({ seq: step.seq, x: me.x, at: now + 180 });
      }
      const { x } = me.pose(now);
      expect(x).toBeGreaterThanOrEqual(previous);
      previous = x;
    }
    expect(sent).toBe(Math.ceil(1800 / stepMs));
  });

  it('빠르게 걸을 때는 칸마다 발만 바꾸고 서 있는 그림을 끼우지 않는다', () => {
    const frames = (stepMs: number) => {
      me.spawn(5, 0, Dir.Down);
      me.stepMs = stepMs;
      const shown: number[] = [];
      for (let i = 0; i < 2; i++) {
        const start = 9000 + i * stepMs;
        const { seq } = me.step(Dir.Right, start)!;
        shown.push(me.pose(start + stepMs * 0.25).frame, me.pose(start + stepMs * 0.75).frame);
        me.ack(seq, me.x, me.y, true, start + stepMs * 0.75);
      }
      return shown;
    };
    const [slow, fast] = [frames(200), frames(150)];
    expect([slow[1], slow[3]]).toEqual([0, 0]);
    expect(new Set([slow[0], slow[2]])).toEqual(new Set([1, 2]));
    expect([fast[1], fast[3]]).toEqual([fast[0], fast[2]]);
    expect(new Set(fast)).toEqual(new Set([1, 2]));
  });

  it('답을 받지 못한 요청은 3개까지만 보낸다', () => {
    for (const now of [1000, 1300, 1600]) expect(me.step(Dir.Right, now)).not.toBeNull();
    expect(me.step(Dir.Right, 1900)).toBeNull();
    me.ack(1, 6, 0, true, 1950);
    expect(me.step(Dir.Right, 1950)).toEqual({ seq: 4, dir: Dir.Right });
  });

  it('걸음이 빠르면 서버의 줄이 길어진 만큼 더 보낸다', () => {
    expect([300, 200, 150, 100, 75].map(unackedRoom)).toEqual([3, 3, 3, 4, 5]);
    me.stepMs = 75;
    for (let i = 0; i < 5; i++) expect(me.step(Dir.Right, 1000 + i * 75)).not.toBeNull();
    expect(me.step(Dir.Right, 1375)).toBeNull();
  });

  it('거절되면 서버 좌표로 돌아가고 남은 예측을 버린다', () => {
    me.step(Dir.Right, 1000);
    me.step(Dir.Right, 1300);
    me.ack(1, 5, 0, false, 1400);
    expect([me.x, me.y]).toEqual([5, 0]);
    expect(me.pose(1500).x).toBeCloseTo(5);
    // 두 번째 요청의 답이 올 때까지는 걷지 않는다.
    expect(me.step(Dir.Right, 1600)).toBeNull();
    me.ack(2, 5, 0, false, 1650);
    expect(me.step(Dir.Right, 1650)).toEqual({ seq: 3, dir: Dir.Right });
  });

  it('거절한 뒤에 도착한 요청을 서버가 처리했으면 그 자리로 맞춘다', () => {
    me.step(Dir.Right, 1000);
    me.step(Dir.Right, 1300);
    me.ack(1, 5, 0, false, 1400);
    me.ack(2, 6, 0, true, 1600);
    expect(me.pose(1700)).toMatchObject({ x: 6, y: 0 });
    expect(me.step(Dir.Right, 1700)).not.toBeNull();
    expect(me.x).toBe(7);
  });

  it('멀리 어긋나면 미끄러지지 않고 바로 옮긴다', () => {
    me.step(Dir.Right, 1000);
    me.ack(1, 15, 0, false, 1100);
    expect(me.pose(1100).x).toBe(15);
  });

  it('벽 쪽으로는 방향만 한 번 바꾸고, 답이 올 때까지 다음 걸음을 미룬다', () => {
    me.step(Dir.Right, 1000);
    expect(me.step(Dir.Up, 1300)).toEqual({ seq: 2, dir: Dir.Up });
    expect(me.pose(1300)).toMatchObject({ x: 6, y: 0, dir: Dir.Up });
    expect(me.step(Dir.Right, 1310)).toBeNull();
    me.ack(1, 6, 0, true, 1320);
    expect(me.step(Dir.Right, 1330)).toBeNull();
    me.ack(2, 6, 0, false, 1400);
    expect(me.step(Dir.Up, 1400)).toBeNull();
    expect(me.step(Dir.Right, 1400)).toEqual({ seq: 3, dir: Dir.Right });
  });

  it('방향 바꾸기를 기다리는 동안 앞선 걸음의 답이 와도 되돌아가지 않는다', () => {
    me.step(Dir.Right, 1000);
    me.step(Dir.Right, 1300);
    me.step(Dir.Up, 1600);
    me.ack(1, 6, 0, true, 1610);
    expect(me.pose(1700).x).toBe(7);
  });

  it('순간이동하면 전에 보낸 요청의 답은 무시한다', () => {
    me.step(Dir.Right, 1000);
    me.teleport(10, 0);
    me.ack(1, 6, 0, true, 1100);
    expect(me.pose(1100)).toMatchObject({ x: 10, y: 0 });
    expect(me.step(Dir.Left, 1100)).toEqual({ seq: 2, dir: Dir.Left });
  });

  it('seq는 65535 다음에 0이 된다', () => {
    const seqs: number[] = [];
    for (let i = 0; i < 0x10001; i++) {
      const { seq } = me.step(i % 2 ? Dir.Left : Dir.Right, 1000 + i * 300)!;
      me.ack(seq, me.x, me.y, true, 1000 + i * 300);
      seqs.push(seq);
    }
    expect(seqs[0]).toBe(1);
    expect(seqs.slice(-3)).toEqual([0xffff, 0, 1]);
  });
});
