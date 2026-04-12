import { describe, expect, it } from 'vitest';
import { costText, factsOf, lockSentence, powerOfSkill } from '../ui/skill-card';
import { ITEMS, SKILLS, WEAPONS, powerOf } from './data';
import { percentOf, percentText, supportOf } from './gear';
import { ATTACK, HELD, SKILL_NUMBERS } from './server-numbers';
import { type Caster, blowOf, overTimeOf, ratioOf } from './skill-power';
import { focus } from './testing';

const NO_VALUE = new Set(['stun', 'freeze', 'root', 'taunt']);
const skillOf = (name: string) => [...SKILLS.values()].find((skill) => skill.name === name)!;
const itemOf = (name: string) => [...ITEMS.values()].find((item) => item.name === name)!;

/** 서버의 표를 얻을 때와 같은 사람. */
function casterOf(weapon: number, focus: number): Caster {
  const { tier, grade, plus } = HELD[focus]!;
  const item = [...ITEMS.values()].find(
    (one) => one.weapon === weapon && one.tier === tier && one.grade === grade,
  )!;
  return { atk: ATTACK[weapon - 1]![focus]!, focus, weaponAtk: powerOf(item, plus).atk, boon: 0 };
}

describe('지금 내 값', () => {
  it('필살기와 이동 스킬을 뺀 스킬 72개를 전념 0~3으로 쓴 피해와 효과가 서버와 똑같다', () => {
    expect(SKILL_NUMBERS).toHaveLength(SKILLS.size - 2 * WEAPONS.length);
    for (const [index, rows] of SKILL_NUMBERS.entries()) {
      const skill = SKILLS.get(index + 1)!;
      for (const [focus, [damage, ...effects]] of rows.entries()) {
        const caster = casterOf(skill.weapon, focus);
        const mine = [
          skill.hits > 0 ? blowOf(skill, caster) : 0,
          ...skill.effects.map(
            (effect) => overTimeOf(skill, effect, caster) ?? ratioOf(skill, effect, caster),
          ),
        ].map((value) => Number(value.toFixed(6)));
        expect(mine, `${skill.name}, 전념 ${focus}`).toEqual([damage, ...effects]);
        for (const [i, { kind }] of skill.effects.entries()) {
          expect(effects[i] === 0).toBe(NO_VALUE.has(kind));
        }
      }
    }
  });

  it('발도의 피해는 방어력 18인 몬스터에게 실제로 준 184, 214, 245, 275와 같다', () => {
    const blows = [0, 1, 2, 3].map((focus) => blowOf(skillOf('발도'), { atk: 92, focus, weaponAtk: 0, boon: 0 }));
    expect(blows.map((blow) => blow - 18)).toEqual([184, 214, 245, 275]);
  });

  it('오브의 고양은 대장간이 보여 주는 숫자와 같다', () => {
    const [orb, focus] = [itemOf('먹구름 오브'), [0, 0, 0, 0, 0, 0, 0, 3, 0]];
    const smith = supportOf(orb, 0, { focus, powers: focus.map(() => 0) })!;
    expect(percentText(smith.percent)).toBe('35.0%');
    const caster = { atk: 80, focus: 3, weaponAtk: powerOf(orb, 0).atk, boon: 0 };
    expect(powerOfSkill(skillOf('고양'), caster)).toEqual(['공격력 증가 35.0%']);
  });

  it('카드에는 피해, 횟수, 효과를 적고, 걸리기만 하는 것은 적지 않는다', () => {
    const values = (name: string, focus = 0) =>
      powerOfSkill(skillOf(name), { atk: 100, focus, weaponAtk: 20, boon: 0 });
    expect(values('간파', 3)).toEqual(['받는 피해 감소 72.5%']);
    expect(values('쌍격', 1)).toEqual(['피해 126 × 2번 (방어력을 빼기 전)']);
    expect(values('출혈상')).toEqual(['피해 140 (방어력을 빼기 전)', '1초마다 출혈 피해 35']);
    expect(values('흡혈 베기', 3)).toEqual(['피해 304 (방어력을 빼기 전)', '체력 흡수 72.5%']);
    expect(values('염불')).toEqual(['1초마다 체력 회복 3.6%']);
    expect(values('도발')).toEqual([]);
  });

  it('이동 스킬의 카드는 피해 없이 몇 칸을 가는지 적는다', () => {
    expect(factsOf(skillOf('점멸'), 0)).toBe('마력 10 · 재사용 10초 · 6칸 이동');
    expect(factsOf(skillOf('물러서기'), 2)).toBe('마력 5 · 재사용 4초 (원래 6초) · 뒤로 4칸 이동');
    expect(powerOfSkill(skillOf('점멸'), { atk: 100, focus: 3, weaponAtk: 20, boon: 2 })).toEqual([]);
  });

  it('필살기의 카드는 전념 여섯의 배율 1.9로 셈한 피해와 화면 전체라는 범위, 치르는 체력을 적는다', () => {
    const caster = { atk: 100, focus: 6, weaponAtk: 20, boon: 0 };
    const card = (name: string) => [powerOfSkill(skillOf(name), caster), costText(skillOf(name))];
    expect(card('천지개벽')).toEqual([['피해 1520 (방어력을 빼기 전)'], '쓰면 체력이 10%로 떨어집니다']);
    expect(card('천벌')).toEqual([['피해 760 (방어력을 빼기 전)'], null]);
    expect(card('독의 비')).toEqual([['피해 380 × 10번 (1초마다, 방어력을 빼기 전)'], null]);
    expect(factsOf(skillOf('독의 비'), 0)).toBe('마력 30 · 재사용 180초 · 화면 전체');
    expect(factsOf(skillOf('천벌'), 0)).toBe('마력 30 · 재사용 120초 · 사거리 5칸, 대상 둘레 8칸');
    expect(factsOf(skillOf('천수관음'), 0)).toBe('마력 30 · 재사용 120초 · 내 둘레 8칸');
  });

  it('잠긴 필살기의 카드는 조건과 지금 쌓인 수를 두 줄로 적고, 다음에 열릴 칸이면 한 줄로 적는다', () => {
    const state = focus(0, { 1: 2 });
    const sentence = (goal: string | null) => lockSentence(skillOf('천지개벽'), '전념 6번', goal, state);
    expect(sentence(null)).toBe('전념 6번\n지금 2번. 환생하며 이어 쌓습니다');
    expect(sentence('이어 가는 중, 10레벨에 열림')).toBe('전념 6번: 이어 가는 중, 10레벨에 열림');
  });

  it('키우거나 막는 비율은 75%에서, 나머지는 255%에서 멈춘다', () => {
    const strongest = { atk: 100, focus: 6, weaponAtk: 50, boon: 200 };
    const ratio = (name: string) => ratioOf(skillOf(name), skillOf(name).effects[0]!, strongest);
    // 고양은 공격력을 키우고 보호막은 피해를 막는다.
    expect([ratio('고양'), ratio('보호막'), ratio('치유의 손길')]).toEqual([0.75, 0.75, 2.55]);
  });

  it('재사용이 줄었으면 원래 값도 적는다', () => {
    const facts = (name: string, boon: number) => factsOf(skillOf(name), boon);
    expect(facts('발도', 0)).toContain('재사용 4초 ·');
    expect(facts('발도', 1)).toContain('재사용 3초 (원래 4초) ·');
    expect(facts('출혈상', 5)).toContain('재사용 6초 (원래 11초) ·');
    expect(facts('출혈상', 14)).toContain('재사용 0초 (원래 11초) ·');
  });

  it('딱 가운데인 값은 올린다', () => {
    expect([0.2875, 0.4975, 0.0199].map(percentOf)).toEqual([28.8, 49.8, 2]);
  });
});
