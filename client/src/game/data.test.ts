import { describe, expect, it } from 'vitest';
import {
  FOCUS, ITEMS, SKILLS, SKILL_KEYS, WEAPONS, aimsAhead, isMove, isUltimate, isUnlocked, kindOf, powerOf, skillsOf,
  unlockOf,
} from './data';
import { SHOWS } from './skill-show';

const itemOf = (key: string) => [...ITEMS.values()].find((item) => item.key === key)!;

describe('무기와 스킬', () => {
  it('무기마다 스킬 여덟 개와 필살기, 이동 스킬이 있고, 숫자 키 순서가 열리는 순서와 같다', () => {
    for (const { id } of WEAPONS) {
      expect(skillsOf(id).map(({ unlock }) => unlock)).toEqual([
        'base', 'base', 'level1', 'focus1', 'level2', 'focus2', 'level3', 'focus3', 'focus6', 'base',
      ]);
    }
  });

  it('아홉째 칸이 필살기, Z를 누르는 열째 칸이 이동 스킬이다', () => {
    expect(SKILL_KEYS).toEqual(['1', '2', '3', '4', '5', '6', '7', '8', '9', 'Z']);
    for (const { id } of WEAPONS) {
      const skills = skillsOf(id);
      expect(skills).toHaveLength(SKILL_KEYS.length);
      expect(skills.map(isUltimate).indexOf(true)).toBe(8);
      expect(skills.map(isMove)).toEqual([...Array(9).fill(false), true]);
      expect(skills[9]).toMatchObject({ id: 81 + id, target: 'self', power: 0, hits: 0, effects: [] });
    }
    // 활만 뒤로 물러난다.
    const backs = WEAPONS.filter(({ id }) => skillsOf(id)[9]!.shape === 'backstep');
    expect(backs.map(({ key }) => key)).toEqual(['bow']);
  });

  it('레벨로 여는 스킬은 10, 20, 30레벨에, 전념으로 여는 스킬은 쌓인 수만큼 열린다', () => {
    const skills = skillsOf(1);
    expect(skills.map(unlockOf).filter(({ by }) => by === 'level')).toEqual([
      { by: 'level', level: 10 }, { by: 'level', level: 20 }, { by: 'level', level: 30 },
    ]);
    const open = (level: number, focus: number) =>
      skills.filter((skill) => isUnlocked(skill, level, focus)).length;
    // 이동 스킬은 처음부터 열려 있다.
    expect([open(1, 0), open(9, 0), open(10, 1), open(20, 1), open(30, 3)]).toEqual([3, 3, 5, 6, 9]);
    // 넷째와 다섯째 전념은 스킬을 열지 않고, 여섯째는 필살기를 연다.
    expect([open(1, 3), open(1, 5), open(1, 6)]).toEqual([6, 6, 7]);
    expect(isUnlocked(skills[8]!, 30, FOCUS.max - 1)).toBe(false);
  });

  it('무기 item의 번호로 종류를 안다', () => {
    expect([kindOf(1), kindOf(54), kindOf(0)]).toEqual([1, 9, 1]);
  });

  it('활을 뺀 원거리 무기만 스킬의 대상을 저절로 고르고, 나머지는 바라보는 쪽으로 쓴다', () => {
    const itself = WEAPONS.filter((weapon) => !aimsAhead(weapon)).map(({ key }) => key);
    expect(itself).toEqual(['staff', 'orb', 'beads']);
  });

  it('스킬마다 그림이 있고, 없는 스킬의 그림은 없다', () => {
    const keys = [...SKILLS.values()].map(({ key }) => key);
    expect(Object.keys(SHOWS).sort()).toEqual(keys.sort());
  });
});

describe('강화한 능력치', () => {
  it('강화마다 무기는 공격력, 갑옷은 방어력이 적어도 1 오른다', () => {
    const growth = (key: string, stat: 'atk' | 'def') =>
      Array.from({ length: 11 }, (_, plus) => powerOf(itemOf(key), plus)[stat]);
    for (const values of [growth('katana_1a', 'atk'), growth('cotton_robe', 'def')]) {
      expect(values.every((value, i) => i === 0 || value > values[i - 1]!)).toBe(true);
    }
  });

  it('강화하지 않으면 그대로고, 없는 능력치는 생기지 않는다', () => {
    const { atk, def, hp, mp } = itemOf('leather_armor');
    expect(powerOf(itemOf('leather_armor'), 0)).toEqual({ atk, def, hp, mp });
    expect(powerOf(itemOf('leather_armor'), 10)).toMatchObject({ atk: 0, mp: 0 });
  });
});
