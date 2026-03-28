import { describe, expect, it } from 'vitest';
import { BOSS, MONSTERS, type MonsterKind } from './data';
import { blowsToFall, fatalBlows, foeTag, threatOf } from './foes';
import { stats } from './testing';
import { ZONES } from './zones';

const all = [...MONSTERS.values()];
const outer = all.filter(({ zone }) => zone !== undefined && ZONES[zone]!.rebirths !== undefined);
const foe = (change: Partial<MonsterKind>): MonsterKind => ({ ...outer[0]!, atk: 100, min_damage_ratio: 0.25, ...change });

describe('몬스터의 이름표', () => {
  it('가운데 땅은 레벨을, 바깥 땅은 권하는 환생 횟수를 적는다', () => {
    expect(foeTag(MONSTERS.get(1)!)).toBe('Lv.2');
    expect(foeTag(MONSTERS.get(BOSS.id)!)).toBe('Lv.30');
    expect(outer).toHaveLength(43);
    for (const monster of outer) expect(foeTag(monster)).toBe(`환생 ${ZONES[monster.zone!]!.rebirths}+`);
  });
});

describe('몇 대 맞으면 쓰러지는지', () => {
  it('방어력을 뺀 피해로 세고, 아무리 단단해도 공격력의 4분의 1은 들어온다', () => {
    expect(blowsToFall(foe({}), stats({ max_hp: 100, def: 60 }))).toBe(3);
    expect(blowsToFall(foe({}), stats({ max_hp: 100, def: 5000 }))).toBe(4);
    expect(blowsToFall(foe({ atk: 101 }), stats({ max_hp: 104, def: 5000 }))).toBe(4);
    expect(blowsToFall(foe({ atk: 5, min_damage_ratio: 0 }), stats({ max_hp: 100, def: 50 }))).toBe(100);
  });

  it('넷 이하면 아주 위험하고 여덟 이하면 위험하다', () => {
    const threat = (max_hp: number) => threatOf(foe({}), stats({ max_hp, def: 0 }));
    expect([400, 401, 800, 801].map(threat)).toEqual(['deadly', 'risky', 'risky', 'safe']);
  });

  it('가운데 땅의 몬스터와, 아직 능력치를 모를 때는 따지지 않는다', () => {
    const weak = stats({ max_hp: 1, def: 0 });
    for (const monster of all.filter((one) => !outer.includes(one))) expect(threatOf(monster, weak)).toBe('safe');
    expect(threatOf(outer[0]!, null)).toBe('safe');
    expect(threatOf(outer[0]!, weak)).toBe('deadly');
  });

  it('구역의 어느 몬스터에게나 몇 대면 쓰러지는 곳을 안다', () => {
    const weak = stats({ max_hp: 100, def: 0 });
    for (const zone of ZONES) {
      const natives = outer.filter((monster) => monster.zone === zone.id);
      const blows = natives.map((monster) => blowsToFall(monster, weak));
      expect(fatalBlows(zone, weak), zone.key).toBe(natives.length > 0 ? Math.max(...blows) : undefined);
      expect(fatalBlows(zone, stats({ max_hp: 1_000_000 })), zone.key).toBeUndefined();
    }
  });
});
