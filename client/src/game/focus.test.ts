import { describe, expect, it } from 'vitest';
import { FocusBand } from '../net/protocol';
import { SKILLS, WEAPONS, skillsOf } from './data';
import {
  bandAt, bandOf, bandStartText, breakText, brokenText, earnedText, focusState, isOutOfReach, kindsIn, lockText,
  lostSkill, wouldBreak,
} from './focus';
import { LOST_SKILLS } from './server-numbers';
import { Weapon, focus } from './testing';

const { Glaive, Katana, Orb, Bow } = Weapon;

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

describe('이번 구간에 싸운 무기들', () => {
  it('무기마다 한 비트이고, 그대로 되읽는다', () => {
    expect(WEAPONS.map(({ id }) => bandOf(id))).toEqual([1, 2, 4, 8, 16, 32, 64, 128, 256]);
    expect(bandOf(Katana, Orb)).toBe(130);
    expect(kindsIn(130)).toEqual([Katana, Orb]);
    for (const { id } of WEAPONS) expect(kindsIn(bandOf(id))).toEqual([id]);
  });

  it('아직 싸우지 않았거나 깨졌으면 이어 가는 무기가 없다', () => {
    expect(kindsIn(FocusBand.None)).toEqual([]);
    expect(kindsIn(FocusBand.Broken)).toEqual([]);
    expect(FocusBand.Broken).toBe(bandOf(...WEAPONS.map(({ id }) => id)));
  });
});

describe('첫째 전념 칸의 말', () => {
  it.each([
    [1, focus(), 1, '5레벨부터'],
    [12, focus(), 1, '처음 싸우는 무기로 정해집니다'],
    [12, focus(bandOf(Orb)), 1, '이어 가는 중, 20레벨에 열림'],
    [12, focus(bandOf(Glaive)), 1, '이번엔 언월도로 이어 가는 중'],
    [12, focus(FocusBand.Broken), 1, '이번엔 끝남, 20레벨부터 다시'],
    [12, focus(bandOf(Orb), { [Orb]: 1 }), 2, '이어 가는 중, 20레벨에 열림'],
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
    expect(reachable(7, focus(bandOf(Orb)))).toEqual([1, 2, 3]);
    expect(reachable(7, focus(bandOf(Glaive)))).toEqual([1, 2]);
    expect(reachable(15, focus(bandOf(Orb), { [Orb]: 1 }))).toEqual([1, 2, 3]);
    expect(reachable(15, focus(FocusBand.Broken))).toEqual([1]);
    expect(reachable(25, focus())).toEqual([1]);
    expect(reachable(30, focus(FocusBand.None, { [Orb]: 1 }))).toEqual([1]);
  });

  it('잠긴 칸에는 여는 조건을 적고, 열렸으면 적지 않는다', () => {
    const locks = (level: number, state: ReturnType<typeof focus>) =>
      skillsOf(Orb).map((skill) => lockText(skill, state, level));
    expect(locks(1, focus())).toEqual([
      null, null, '10레벨', '전념 1번', '20레벨', '전념 2번', '30레벨', '전념 3번', '열 수 없음',
    ]);
    expect(locks(20, focus(FocusBand.None, { [Orb]: 1 }))).toEqual([
      null, null, null, null, null, '전념 2번', '30레벨', '열 수 없음', '열 수 없음',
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
    expect(breaks(focus(bandOf(Glaive)))).toBe(true);
    expect([focus(bandOf(Orb)), focus(), focus(FocusBand.Broken)].map((state) => breaks(state))).toEqual([
      false, false, false,
    ]);
    expect(breaks(focus(bandOf(Glaive)), 30)).toBe(false);
  });

  it('바꾸면 영영 잃는 스킬을 말하고, 마지막 구간이면 다시 할 수 있다는 말을 뺀다', () => {
    expect(breakText(focus(bandOf(Glaive)), 6, Bow)).toBe(
      '활로 싸우면 언월도 전념이 끝나고 8번 스킬(월광참)은 앞으로 열 수 없습니다. 새 전념은 10레벨부터 할 수 있습니다',
    );
    expect(breakText(focus(bandOf(Glaive)), 25, Orb)).toBe(
      '오브로 싸우면 언월도 전념이 끝나고 4번 스킬(발목 베기)은 앞으로 열 수 없습니다',
    );
  });

  it.each([[6, 0, 8], [15, 1, 8], [15, 0, 6], [25, 0, 4], [25, 1, 6], [25, 2, 8]])(
    '%i레벨에 쌓인 전념이 %i이면 %i번 칸을 잃는다',
    (level, count, key) => {
      expect(lostSkill(focus(bandOf(Glaive), { [Glaive]: count }), level).key).toBe(key);
    },
  );

  it('경고한 스킬은 서버에서 정말 열 수 없게 되고, 그때 칸에 "열 수 없음"이 새로 적히는 것과 같다', () => {
    for (const { id: kind } of WEAPONS) {
      const unreachable = (state: ReturnType<typeof focus>, level: number) =>
        skillsOf(kind).filter((skill) => lockText(skill, state, level) === '열 수 없음');
      for (const [start, count, lost] of LOST_SKILLS[kind - 1]!) {
        for (let level = start; level < bandAt(start)!.end; level++) {
          const going = focus(bandOf(kind), { [kind]: count });
          const broken = focus(FocusBand.Broken, { [kind]: count });
          expect(lostSkill(going, level).skill).toBe(SKILLS.get(lost));
          const before = unreachable(going, level);
          const added = unreachable(broken, level).filter((skill) => !before.includes(skill));
          expect(added).toEqual([SKILLS.get(lost)]);
        }
      }
    }
  });

  it('끝나면 언제까지 마음껏 싸워도 되는지 알린다', () => {
    expect(brokenText(6, Glaive)).toBe('언월도 전념이 끝났습니다. 10레벨까지는 어떤 무기로 싸워도 됩니다');
    expect(brokenText(20, Bow)).toBe('활 전념이 끝났습니다. 이제 어떤 무기로 싸워도 됩니다');
  });

  it('전념이 쌓이면 어느 무기가 얼마나 강해졌는지 알린다', () => {
    const at = (count: number) => focus(FocusBand.None, { [Glaive]: 1, [Orb]: count });
    expect(earnedText(at(0), at(1))).toBe('오브 전념 1: 이 무기의 스킬이 모두 15% 강해졌습니다');
    expect(earnedText(at(2), at(3))).toBe('오브 전념 3: 이 무기의 스킬이 모두 45% 강해졌습니다');
    expect(earnedText(at(2), at(2))).toBeNull();
  });
});
