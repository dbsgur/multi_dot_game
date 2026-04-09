import { describe, expect, it } from 'vitest';
import { Dir } from '../net/protocol';
import { SKILLS } from './data';
import { Effects } from './effects';
import { FX, frameAt } from './fx';
import type { Pose } from './motion';
import { SHOWS, Stage, showBlow } from './skill-show';

const from: Pose = { x: 10, y: 10, dir: Dir.Down, frame: 0, walking: false };

function stageAt(at: { x: number; y: number }, caster: string | null = '나') {
  const effects = new Effects<string>();
  const stage = new Stage(effects, { size: 6, range: 6 }, caster, from, at, 1000, false);
  return { effects, stage };
}

describe('스킬의 그림', () => {
  it.each([
    [{ x: 14, y: 10 }, 0, false],
    [{ x: 6, y: 10 }, 0, true],
    [{ x: 10, y: 14 }, Math.PI / 2, false],
    [{ x: 10, y: 6 }, -Math.PI / 2, false],
  ])('날아가는 것은 가는 쪽을 본다 (%o)', (at, turn, flipX) => {
    const { effects, stage } = stageAt(at);
    stage.fly('arrow');
    expect(effects.list[0]).toMatchObject({ dx: at.x - 10, dy: at.y - 10, flipX });
    expect(effects.list[0]!.turn).toBeCloseTo(turn);
  });

  it.each([
    [{ x: 11, y: 10 }, true], [{ x: 9, y: 10 }, false],
  ])('몸에서 나가는 것은 왼쪽을 본 그림이라 오른쪽이면 뒤집는다 (%o)', (at, flipX) => {
    const { effects, stage } = stageAt(at);
    stage.strike('slash');
    expect(effects.list[0]).toMatchObject({ ...at, flipX });
  });

  it('직선은 바라보는 쪽으로 칸마다 잇고 끝만 다르다', () => {
    const { effects, stage } = stageAt({ x: 12, y: 10 });
    stage.line(4);
    expect(effects.list.map(({ kind, x, y }) => [kind, x, y])).toEqual([
      ['line', 11, 10], ['line', 12, 10], ['line', 13, 10], ['line_tip', 14, 10],
    ]);
  });

  it('꿰뚫는 화살은 대상을 지나 끝까지 가고, 대상을 지날 때 맞은 것으로 본다', () => {
    const { effects, stage } = stageAt({ x: 13, y: 10 });
    const landsIn = stage.pierce('arrow', 6, 600);
    expect(effects.list[0]).toMatchObject({ dx: 6, dy: 0, end: 1600 });
    expect(landsIn).toBe(300);
  });

  it('쓴 사람이 보이지 않으면 가리킨 자리에 떨어지는 것만 그린다', () => {
    const drawn = (key: string) => {
      const { effects, stage } = stageAt({ x: 12, y: 10 }, null);
      SHOWS[key]!.cast?.(stage);
      return effects.list.map(({ kind }) => kind);
    };
    expect(drawn('staff_meteor')).toEqual(['meteor']);
    expect(drawn('staff_fireball')).toEqual(['fire']);
    expect(drawn('glaive_whirl')).toEqual([]);
    expect(drawn('glaive_moon')).toEqual([]);
  });

  it('어느 쪽을 봐도 스킬 81개를 모두 그릴 수 있다', () => {
    const around = [[1, 0], [-1, 0], [0, 1], [0, -1], [0, 0]] as const;
    for (const { key, size, range } of SKILLS.values()) {
      for (const [dx, dy] of around) {
        const effects = new Effects<string>();
        const at = { x: 10 + dx * range, y: 10 + dy * range };
        const landsIn = SHOWS[key]!.cast?.(new Stage(effects, { size, range }, '나', from, at, 0, false)) ?? 0;
        expect(landsIn).toBeGreaterThanOrEqual(0);
        expect(effects.list.every(({ x, y, turn }) => Number.isFinite(x + y + turn))).toBe(true);
      }
    }
  });

  it('기본 공격은 멀리서 쏘는 무기만 날아간다', () => {
    const flies = (weapon: string) => showBlow(stageAt({ x: 13, y: 10 }).stage, weapon) > 0;
    const keys = ['glaive', 'great_shield', 'beads', 'staff', 'bow', 'orb'];
    expect(keys.filter(flies)).toEqual(['staff', 'bow', 'orb']);
  });
});

describe('그림을 넘기는 때', () => {
  it('한 번 넘기는 그림은 시간을 고르게 나누고 마지막 장에서 끝난다', () => {
    const { ms, frames } = FX.slash;
    expect(frameAt('slash', 0, ms)).toBe(0);
    expect(frameAt('slash', ms - 1, ms)).toBe(frames - 1);
  });

  it('되풀이하는 그림은 다시 처음 장으로 돌아간다', () => {
    const { loopMs, frames } = FX.stun;
    expect(frameAt('stun', loopMs! * frames, 5000)).toBe(0);
  });

  it('머무는 그림은 가운데 장으로 버티다가 끝날 때만 마지막 장이 된다', () => {
    const { ms, frames, hold } = FX.ice;
    expect(frameAt('ice', ms / 2, ms)).toBe(hold!.at);
    expect(frameAt('ice', ms - 1, ms)).toBe(frames - 1);
  });
});
