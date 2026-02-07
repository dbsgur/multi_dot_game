import { describe, expect, it } from 'vitest';
import skillData from '@shared/data/skills.json' with { type: 'json' };
import { StatusKind } from '../net/protocol';
import { Statuses, describeStatus, statusText } from './status';

/** 바로 끝나서 걸려 있지 않는 효과. */
const INSTANT = ['heal', 'mana', 'lifesteal'];

describe('걸린 효과', () => {
  it('스킬이 거는 효과마다 이름과 그림이 있다', () => {
    const kinds = new Set(skillData.skills.flatMap(({ effects }) => effects.map(({ kind }) => kind)));
    const known = Object.keys(StatusKind);
    expect([...kinds].filter((kind) => !INSTANT.includes(kind) && !known.includes(kind))).toEqual([]);
    for (const kind of Object.values(StatusKind)) expect(describeStatus(kind)!.name).not.toBe('');
    expect(describeStatus(200)).toBeNull();
  });

  it('같은 효과가 다시 걸리면 새것으로 바뀌고, 시간이 되면 알리지 않아도 끝난다', () => {
    const statuses = new Statuses();
    statuses.set(StatusKind.atk_up, 20, 4000, null, 1000);
    statuses.set(StatusKind.atk_up, 30, 4000, '달빛', 3000);
    expect(statuses.active(6999)).toEqual([
      { kind: StatusKind.atk_up, value: 30, until: 7000, by: '달빛' },
    ]);
    expect(statuses.active(7000)).toEqual([]);
  });

  it('세기와 건 사람을 적되, 걸렸는지만 뜻이 있는 효과에는 세기를 적지 않는다', () => {
    const text = (kind: number, value: number, by: string | null) =>
      statusText({ kind, value, by, until: 0 });
    expect(text(StatusKind.atk_up, 20, '달빛')).toBe('공격력 증가 20%, 달빛');
    expect(text(StatusKind.stun, 100, null)).toBe('기절');
  });
});
