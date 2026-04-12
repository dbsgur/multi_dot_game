import { describe, expect, it } from 'vitest';
import { FocusBand } from '../net/protocol';
import { SKILLS, WEAPONS, isUltimate, skillsOf } from './data';
import {
  NEXT_LIFE_TEXT, bandAt, bandOf, bandStartText, breakText, brokenText, earnedLines, focusState, isOutOfReach,
  kindsIn, lockText, lossesOf, skillAt, ultimateProgress, wouldBreak,
} from './focus';
import { LOST_SKILLS } from './server-numbers';
import { Weapon, focus } from './testing';

const { Glaive, Katana, Staff, Orb, Bow } = Weapon;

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

  it('다 채웠거나 이번 삶에 더 쌓을 수 없으면 적지 않는다', () => {
    expect(focusState(focus(FocusBand.None, { [Orb]: 6 }), 7, Orb)).toBeNull();
    expect(focusState(focus(FocusBand.None, { [Orb]: 3 }), 30, Orb)).toBeNull();
    expect(focusState(focus(FocusBand.Broken), 22, Orb)).toBeNull();
  });

  it('스킬이 열리지 않는 넷째와 다섯째는 쌓인다고 한다', () => {
    const going = (count: number) => focusState(focus(bandOf(Orb), { [Orb]: count }), 12, Orb);
    expect(going(3)).toEqual({ slot: 4, text: '이어 가는 중, 20레벨에 쌓임' });
    expect(going(4)).toEqual({ slot: 5, text: '이어 가는 중, 20레벨에 쌓임' });
    expect(going(5)).toEqual({ slot: 6, text: '이어 가는 중, 20레벨에 열림' });
  });

  it.each([
    [2, bandOf(), '처음 싸우는 2종류로 정해집니다'],
    [3, bandOf(), '처음 싸우는 3종류로 정해집니다'],
    [3, bandOf(Glaive, Orb), '이어 가는 중, 20레벨에 열림'],
    [2, bandOf(Glaive), '싸우면 함께 이어 감 (1 / 2종류)'],
    [3, bandOf(Glaive, Bow), '싸우면 함께 이어 감 (2 / 3종류)'],
    [2, bandOf(Glaive, Bow), '이번엔 언월도, 활로 이어 가는 중'],
    [3, bandOf(Glaive, Bow, Katana), '이번엔 다른 3종류로 이어 가는 중'],
    [3, FocusBand.Broken, '이번엔 끝남, 20레벨부터 다시'],
  ])('%i종류를 함께 이어 갈 수 있으면 남은 자리도 말한다: %i', (most, band, text) => {
    expect(focusState(focus(band, {}, most), 12, Orb)).toEqual({ slot: 1, text });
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
    // 다른 무기로 이어 가는 중이어도 자리가 남았으면 이번 구간을 센다.
    expect(reachable(25, focus(bandOf(Glaive), {}, 2))).toEqual([1]);
    expect(reachable(25, focus(bandOf(Glaive, Bow), {}, 2))).toEqual([]);
  });

  it('잠긴 칸에는 여는 조건을 적고, 열렸으면 적지 않는다', () => {
    const locks = (level: number, state: ReturnType<typeof focus>) =>
      skillsOf(Orb).map((skill) => lockText(skill, state, level));
    expect(locks(1, focus())).toEqual([
      null, null, '10레벨', '전념 1번', '20레벨', '전념 2번', '30레벨', '전념 3번', '전념 6번', null,
    ]);
    expect(locks(20, focus(FocusBand.None, { [Orb]: 1 }))).toEqual([
      null, null, null, null, null, '전념 2번', '30레벨', NEXT_LIFE_TEXT, '전념 6번', null,
    ]);
  });

  it('필살기는 언제나 여섯 번이라고 적고 지금 쌓인 수를 말하며, 다 채우면 1레벨에서도 열린다', () => {
    const ultimate = skillsOf(Orb).find(isUltimate)!;
    expect(lockText(ultimate, focus(FocusBand.None, { [Orb]: 5 }), 30)).toBe('전념 6번');
    expect(ultimateProgress(focus(FocusBand.None, { [Orb]: 2 }), Orb)).toBe('지금 2번. 환생하며 이어 쌓습니다');
    expect(lockText(ultimate, focus(FocusBand.None, { [Orb]: 6 }), 1)).toBeNull();
  });
});

describe('전념 안내', () => {
  it('구간이 시작되면 지금 든 무기와 구간이 끝나는 레벨을 넣는다', () => {
    expect(bandStartText(focus(), 5, Orb)).toBe(
      '지금 든 무기: 오브. 이제 한 종류 무기로만 싸우면 10레벨에 스킬이 두 개 열립니다',
    );
    expect(bandStartText(focus(0, {}, 3), 5, Orb)).toBe(
      '지금 든 무기: 오브. 이제 3종류까지만 싸우면 10레벨에 싸운 무기마다 스킬이 두 개 열립니다',
    );
  });

  it('구간 안내는 손에 든 무기의 다음 전념이 몇 번째인지에 따라 다르다', () => {
    const text = (count: number, most = 1) => bandStartText(focus(0, { [Katana]: count }, most), 10, Katana);
    const ready = '지금 든 무기: 카타나. 이제 한 종류 무기로만 싸우면 20레벨에';
    expect(text(2)).toBe(`${ready} 스킬이 두 개 열립니다`);
    expect(text(3)).toBe(`${ready} 카타나 전념이 4번이 되어 스킬이 모두 60% 강해집니다`);
    expect(text(4)).toBe(`${ready} 카타나 전념이 5번이 되어 스킬이 모두 75% 강해집니다`);
    expect(text(5)).toBe(`${ready} 카타나 필살기(천하일섬)가 열립니다`);
    expect(text(5, 3)).toContain('이제 3종류까지만 싸우면');
  });

  it('이미 다 채운 무기를 들었으면 다른 무기에 쌓인다고 하고, 아홉이 모두 찼으면 말하지 않는다', () => {
    expect(bandStartText(focus(0, { [Katana]: 6 }), 5, Katana)).toBe(
      '카타나는 전념을 다 채웠습니다. 다른 무기로 싸우면 그 무기에 전념이 쌓입니다',
    );
    expect(bandStartText(focus(0, { [Bow]: 6 }), 5, Bow)).toMatch(/^활은 전념을/);
    const all = Object.fromEntries(WEAPONS.map(({ id }) => [id, 6]));
    expect(bandStartText(focus(0, all), 5, Katana)).toBeNull();
  });

  it('이어 가는 중에 다른 종류로 싸울 때만 깨진다', () => {
    const breaks = (state: ReturnType<typeof focus>, level = 7) => wouldBreak(state, level, Orb);
    expect(breaks(focus(bandOf(Glaive)))).toBe(true);
    expect([focus(bandOf(Orb)), focus(), focus(FocusBand.Broken)].map((state) => breaks(state))).toEqual([
      false, false, false,
    ]);
    expect(breaks(focus(bandOf(Glaive)), 30)).toBe(false);
  });

  it('자리가 남았으면 다른 종류로 싸워도 깨지지 않고, 다 찼으면 깨진다', () => {
    const breaks = (band: number, most: number) => wouldBreak(focus(band, {}, most), 7, Orb);
    expect(breaks(bandOf(Glaive), 2)).toBe(false);
    expect(breaks(bandOf(Glaive, Bow), 2)).toBe(true);
    expect(breaks(bandOf(Glaive, Bow), 3)).toBe(false);
    expect(breaks(bandOf(Glaive, Orb), 2)).toBe(false);
  });

  it('이어 가던 무기가 모두 더 얻을 것이 없으면 깨져도 잃는 것이 없다', () => {
    const breaks = (level: number, count: number, more = {}, band = bandOf(Glaive), most = 1) =>
      wouldBreak(focus(band, { [Glaive]: count, ...more }, most), level, Orb);
    expect([5, 6].map((count) => breaks(25, count))).toEqual([true, false]);
    // 남은 두 구간만으로 여섯을 채우므로 이번 것을 놓쳐도 된다.
    expect([3, 4, 5].map((count) => breaks(7, count))).toEqual([true, false, false]);
    expect(breaks(25, 6, { [Bow]: 6 }, bandOf(Glaive, Bow), 2)).toBe(false);
    expect(breaks(25, 6, { [Bow]: 5 }, bandOf(Glaive, Bow), 2)).toBe(true);
  });

  it('바꾸면 환생하기 전에는 열 수 없는 스킬을 말하고, 마지막 구간이면 다시 할 수 있다는 말을 뺀다', () => {
    expect(breakText(focus(bandOf(Glaive)), 6, Bow)).toBe(
      '활로 싸우면 언월도 전념이 끝나고 8번 스킬(월광참)은 환생하기 전에는 열 수 없습니다. 새 전념은 10레벨부터 할 수 있습니다',
    );
    expect(breakText(focus(bandOf(Glaive)), 25, Orb)).toBe(
      '오브로 싸우면 언월도 전념이 끝나고 4번 스킬(발목 베기)은 환생하기 전에는 열 수 없습니다',
    );
  });

  it('넷째와 다섯째는 몇 번째인지, 여섯째는 필살기의 이름을 말한다', () => {
    const text = (count: number) => breakText(focus(bandOf(Katana), { [Katana]: count }), 15, Bow);
    const later = '새 전념은 20레벨부터 할 수 있습니다';
    expect(text(1)).toBe(
      `활로 싸우면 카타나 전념이 끝나고 8번 스킬(무념무상)은 환생하기 전에는 열 수 없습니다. ${later}`,
    );
    expect(text(2)).toBe(`활로 싸우면 카타나 전념이 끝나고 환생하기 전에는 전념 4번째를 얻을 수 없습니다. ${later}`);
    expect(text(3)).toBe(`활로 싸우면 카타나 전념이 끝나고 환생하기 전에는 전념 5번째를 얻을 수 없습니다. ${later}`);
    expect(text(4)).toBe(
      `활로 싸우면 카타나 전념이 끝나고 필살기(천하일섬)는 환생하기 전에는 열 수 없습니다. ${later}`,
    );
  });

  it('여럿을 이어 가다 바꾸면 잃을 것이 있는 무기를 모두 적는다', () => {
    const band = bandOf(Glaive, Orb);
    const text = (counts: Record<number, number>) => breakText(focus(band, counts, 2), 25, Bow);
    const ends = '활로 싸우면 이어 가던 전념(언월도, 오브)이 모두 끝나고, 무기마다';
    expect(text({})).toBe(`${ends} 스킬 하나를 환생하기 전에는 열 수 없습니다`);
    expect(text({ [Glaive]: 5, [Orb]: 5 })).toBe(`${ends} 필살기를 환생하기 전에는 열 수 없습니다`);
    expect(text({ [Glaive]: 1, [Orb]: 3 })).toBe(`${ends} 전념 하나를 환생하기 전에는 얻을 수 없습니다`);
    // 이미 다 채운 무기는 잃을 것이 없다.
    expect(text({ [Glaive]: 6 })).toBe(
      '활로 싸우면 오브 전념이 끝나고 4번 스킬(마력 순환)은 환생하기 전에는 열 수 없습니다',
    );
    expect(breakText(focus(band, {}, 2), 7, Staff)).toMatch(/새 전념은 10레벨부터 할 수 있습니다$/);
  });

  it.each([[6, 0, 8], [15, 1, 8], [15, 0, 6], [25, 0, 4], [25, 1, 6], [25, 2, 8]])(
    '%i레벨에 쌓인 전념이 %i이면 %i번 칸을 잃는다',
    (level, count, key) => {
      const [loss] = lossesOf(focus(bandOf(Glaive), { [Glaive]: count }), level);
      expect(skillAt(Glaive, loss!.slot)!.key).toBe(key);
    },
  );

  it('경고한 스킬은 서버에서 정말 열 수 없게 되고, 그때 칸에 "환생해서 이어 쌓기"가 새로 적히는 것과 같다', () => {
    for (const { id: kind } of WEAPONS) {
      const unreachable = (state: ReturnType<typeof focus>, level: number) =>
        skillsOf(kind).filter((skill) => lockText(skill, state, level) === NEXT_LIFE_TEXT);
      for (const [start, count, lost] of LOST_SKILLS[kind - 1]!) {
        for (let level = start; level < bandAt(start)!.end; level++) {
          const going = focus(bandOf(kind), { [kind]: count });
          const broken = focus(FocusBand.Broken, { [kind]: count });
          const [loss] = lossesOf(going, level);
          expect(skillAt(kind, loss!.slot)!.skill).toBe(SKILLS.get(lost));
          const before = unreachable(going, level);
          const added = unreachable(broken, level).filter((skill) => !before.includes(skill));
          expect(added).toEqual([SKILLS.get(lost)]);
        }
      }
    }
  });

  it('끝나면 언제까지 마음껏 싸워도 되는지 알린다', () => {
    expect(brokenText(6, [Glaive])).toBe('언월도 전념이 끝났습니다. 10레벨까지는 어떤 무기로 싸워도 됩니다');
    expect(brokenText(20, [Bow])).toBe('활 전념이 끝났습니다. 이제 어떤 무기로 싸워도 됩니다');
    expect(brokenText(6, [Glaive, Orb])).toBe(
      '이어 가던 전념이 모두 끝났습니다. 10레벨까지는 어떤 무기로 싸워도 됩니다',
    );
  });

  it('전념이 쌓이면 늘어난 무기만 얼마나 강해졌는지 알린다', () => {
    const at = (count: number) => focus(FocusBand.None, { [Glaive]: 1, [Orb]: count });
    expect(earnedLines(at(0), at(1))).toEqual(['오브 전념 1: 이 무기의 스킬이 모두 15% 강해졌습니다']);
    expect(earnedLines(at(3), at(4))).toEqual(['오브 전념 4: 이 무기의 스킬이 모두 60% 강해졌습니다']);
    expect(earnedLines(at(2), at(2))).toEqual([]);
    const both = focus(FocusBand.None, { [Katana]: 1, [Orb]: 2 });
    expect(earnedLines(focus(FocusBand.None, { [Orb]: 1 }), both)).toEqual([
      '카타나 전념 1(15%), 오브 전념 2(30%): 스킬이 모두 강해졌습니다',
    ]);
  });

  it('여섯을 채우면 필살기가 열렸다고 먼저 알린다', () => {
    const at = (count: number) => focus(FocusBand.None, { [Katana]: count });
    expect(earnedLines(at(5), at(6))).toEqual([
      '필살기 천하일섬(9번)이 열렸습니다.', '카타나 전념 6: 이 무기의 스킬이 모두 90% 강해졌습니다',
    ]);
  });
});
