import { describe, expect, it } from 'vitest';
import { FocusBand } from '../net/protocol';
import { skillsOf } from './data';
import {
  bandAt, bandStartText, breakText, focusState, isOutOfReach, lockText, wouldBreak,
} from './focus';
import { Weapon, focus } from './testing';

const { Glaive, Orb, Bow } = Weapon;

describe('전념 구간', () => {
  it('5~10, 10~20, 20~30레벨 셋이고 그 밖은 세지 않는다', () => {
    const at = (level: number) => {
      const band = bandAt(level);
      return band && [band.index, band.end];
    };
    expect([4, 5, 9, 10, 19, 20, 29, 30].map(at)).toEqual([
      null, [0, 10], [0, 10], [1, 20], [1, 20], [2, 30], [2, 30], null,
    ]);
  });
});

describe('첫째 전념 칸의 말', () => {
  it.each([
    [1, focus(), 1, '5레벨부터'],
    [12, focus(), 1, '처음 싸우는 무기로 정해집니다'],
    [12, focus(Orb), 1, '이어 가는 중, 20레벨에 열림'],
    [12, focus(Glaive), 1, '이번엔 언월도로 이어 가는 중'],
    [12, focus(FocusBand.Broken), 1, '이번엔 끝남, 20레벨부터 다시'],
    [12, focus(Orb, { [Orb]: 1 }), 2, '이어 가는 중, 20레벨에 열림'],
  ])('%i레벨, %o', (level, state, slot, text) => {
    expect(focusState(state, level, Orb)).toEqual({ slot, text });
  });

  it('셋을 다 열었거나 더 열 수 없으면 적지 않는다', () => {
    expect(focusState(focus(FocusBand.None, { [Orb]: 3 }), 30, Orb)).toBeNull();
    expect(focusState(focus(FocusBand.Broken), 22, Orb)).toBeNull();
  });
});

describe('열 수 없는 칸', () => {
  it('쌓인 전념과 남은 구간을 더해도 모자라면 열 수 없다', () => {
    const reachable = (level: number, state: ReturnType<typeof focus>) =>
      [1, 2, 3].filter((slot) => !isOutOfReach(state, level, Orb, slot));
    expect(reachable(1, focus())).toEqual([1, 2, 3]);
    expect(reachable(7, focus(Orb))).toEqual([1, 2, 3]);
    expect(reachable(7, focus(Glaive))).toEqual([1, 2]);
    expect(reachable(15, focus(Orb, { [Orb]: 1 }))).toEqual([1, 2, 3]);
    expect(reachable(15, focus(FocusBand.Broken))).toEqual([1]);
    expect(reachable(25, focus())).toEqual([1]);
    expect(reachable(30, focus(FocusBand.None, { [Orb]: 1 }))).toEqual([1]);
  });

  it('잠긴 칸에는 여는 조건을 적고, 열렸으면 적지 않는다', () => {
    const locks = (level: number, state: ReturnType<typeof focus>) =>
      skillsOf(Orb).map((skill) => lockText(skill, state, level));
    expect(locks(1, focus())).toEqual([
      null, null, '10레벨', '전념 1번', '20레벨', '전념 2번', '30레벨', '전념 3번',
    ]);
    expect(locks(20, focus(FocusBand.None, { [Orb]: 1 }))).toEqual([
      null, null, null, null, null, '전념 2번', '30레벨', '열 수 없음',
    ]);
  });
});

describe('전념 안내', () => {
  it('구간이 시작되면 지금 든 무기와 구간이 끝나는 레벨을 넣는다', () => {
    expect(bandStartText(5, Orb)).toBe(
      '지금 든 무기: 오브. 이제 한 종류 무기로만 싸우면 10레벨에 스킬이 두 개 열립니다',
    );
  });

  it('이어 가는 중에 다른 종류로 싸울 때만 깨진다', () => {
    const breaks = (state: ReturnType<typeof focus>, level = 7) => wouldBreak(state, level, Orb);
    expect(breaks(focus(Glaive))).toBe(true);
    expect([focus(Orb), focus(), focus(FocusBand.Broken)].map((state) => breaks(state))).toEqual([
      false, false, false,
    ]);
    expect(breaks(focus(Glaive), 30)).toBe(false);
  });

  it('마지막 구간이면 다시 할 수 있다는 말을 뺀다', () => {
    expect(breakText(focus(Glaive), 7, Orb)).toBe(
      '오브로 싸우면 언월도 전념이 끝납니다. 10레벨에 스킬이 하나만 열리고, 10레벨부터 다시 할 수 있습니다',
    );
    expect(breakText(focus(Bow), 25, Orb)).toBe(
      '오브로 싸우면 활 전념이 끝납니다. 30레벨에 스킬이 하나만 열립니다',
    );
  });
});
