import { describe, expect, it } from 'vitest';
import { powerOfSkill } from '../ui/skill-card';
import { ITEMS, SKILLS, WEAPONS, powerOf } from './data';
import { percentOf, percentText, supportOf } from './gear';
import { ATTACK, HELD, SKILL_NUMBERS } from './server-numbers';
import { type Caster, blowOf, overTimeOf, ratioOf } from './skill-power';

const NO_VALUE = new Set(['stun', 'freeze', 'root', 'taunt']);
const skillOf = (name: string) => [...SKILLS.values()].find((skill) => skill.name === name)!;
const itemOf = (name: string) => [...ITEMS.values()].find((item) => item.name === name)!;

/** 서버의 표를 얻을 때와 같은 사람. */
function casterOf(weapon: number, focus: number): Caster {
  const { tier, grade, plus } = HELD[focus]!;
  const item = [...ITEMS.values()].find(
    (one) => one.weapon === weapon && one.tier === tier && one.grade === grade,
  )!;
  return { atk: ATTACK[weapon - 1]![focus]!, focus, weaponAtk: powerOf(item, plus).atk };
}

describe('지금 내 값', () => {
  it('필살기를 뺀 스킬 72개를 전념 0~3으로 쓴 피해와 효과가 서버와 똑같다', () => {
    expect(SKILL_NUMBERS).toHaveLength(SKILLS.size - WEAPONS.length);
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
    const blows = [0, 1, 2, 3].map((focus) => blowOf(skillOf('발도'), { atk: 92, focus, weaponAtk: 0 }));
    expect(blows.map((blow) => blow - 18)).toEqual([184, 214, 245, 275]);
  });

  it('오브의 고양은 대장간이 보여 주는 숫자와 같다', () => {
    const [orb, focus] = [itemOf('먹구름 오브'), [0, 0, 0, 0, 0, 0, 0, 3, 0]];
    const smith = supportOf(orb, 0, focus)!;
    expect(percentText(smith.percent)).toBe('35.0%');
    const caster = { atk: 80, focus: 3, weaponAtk: powerOf(orb, 0).atk };
    expect(powerOfSkill(skillOf('고양'), caster)).toEqual(['공격력 증가 35.0%']);
  });

  it('카드에는 피해, 횟수, 효과를 적고, 걸리기만 하는 것은 적지 않는다', () => {
    const values = (name: string, focus = 0) =>
      powerOfSkill(skillOf(name), { atk: 100, focus, weaponAtk: 20 });
    expect(values('간파', 3)).toEqual(['받는 피해 감소 72.5%']);
    expect(values('쌍격', 1)).toEqual(['피해 126 × 2번 (방어력을 빼기 전)']);
    expect(values('출혈상')).toEqual(['피해 140 (방어력을 빼기 전)', '1초마다 출혈 피해 35']);
    expect(values('흡혈 베기', 3)).toEqual(['피해 304 (방어력을 빼기 전)', '체력 흡수 72.5%']);
    expect(values('염불')).toEqual(['1초마다 체력 회복 3.6%']);
    expect(values('도발')).toEqual([]);
  });

  it('딱 가운데인 값은 올린다', () => {
    expect([0.2875, 0.4975, 0.0199].map(percentOf)).toEqual([28.8, 49.8, 2]);
  });
});
