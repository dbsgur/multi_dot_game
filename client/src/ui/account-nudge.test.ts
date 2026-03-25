import { describe, expect, it } from 'vitest';
import { type Moment, Nudge } from './account-nudge';

const calm: Moment = { now: 100_000, guest: true, level: 5, inTown: false, dead: false };

describe('Nudge', () => {
  it('5레벨 게스트에게 한 번만 권한다', () => {
    const nudge = new Nudge(false);
    expect(nudge.due({ ...calm, level: 4 })).toBe(false);
    expect(nudge.due(calm)).toBe(true);
    expect(nudge.due(calm)).toBe(false);
  });

  it('가입한 사람과 이미 권한 캐릭터에게는 권하지 않는다', () => {
    expect(new Nudge(false).due({ ...calm, guest: false })).toBe(false);
    expect(new Nudge(true).due(calm)).toBe(false);
  });

  it('싸운 지 5초가 지나야 권하고, 안전지대에서는 기다리지 않는다', () => {
    const nudge = new Nudge(false);
    nudge.fought(calm.now - 4999);
    expect(nudge.due(calm)).toBe(false);
    expect(nudge.due({ ...calm, inTown: true })).toBe(true);

    const patient = new Nudge(false);
    patient.fought(calm.now - 5000);
    expect(patient.due(calm)).toBe(true);
  });

  it('레벨이 오른 직후에는 전념 안내가 먼저다', () => {
    const nudge = new Nudge(false);
    nudge.levelUp(calm.now - 1000);
    expect(nudge.due({ ...calm, inTown: true })).toBe(false);
    expect(nudge.due({ ...calm, now: calm.now + 7000 })).toBe(true);
  });

  it('쓰러져 있을 때는 권하지 않는다', () => {
    expect(new Nudge(false).due({ ...calm, dead: true })).toBe(false);
  });
});
