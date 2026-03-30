import { describe, expect, it } from 'vitest';
import type { ServerMsg } from '../net/protocol';
import { Combat, Refusal } from './combat';
import { MAX_LEVEL, skillsOf } from './data';
import { SCREEN } from './targeting';
import { Weapon, boons, focus, inkRabbit, monsterOf, receive, stats, worldWith } from './testing';

const { Glaive, Orb } = Weapon;
const ULTIMATE = 8;
const NO_TARGET = { type: 'Refused', reason: Refusal.NoTarget };

const enter = (kind: number, ...foes: ServerMsg[]) => {
  const world = worldWith(
    kind, boons(), focus(0, { [kind]: 6 }),
    stats({ level: MAX_LEVEL, mp: 100, max_mp: 100, hp: 300, max_hp: 300 }), ...foes,
  );
  return { world, combat: new Combat(world) };
};
const cast = (kind: number) => ({ type: 'Skill', skill: skillsOf(kind)[ULTIMATE]!.id, target: 0 });

describe('화면 전체를 때리는 스킬', () => {
  it.each([[Glaive], [Orb]])('%i번 무기는 몬스터가 하나도 없으면 보내지 않는다', (kind) => {
    const { combat } = enter(kind);
    expect(combat.skill(ULTIMATE, 2000)).toEqual(NO_TARGET);
    // 몇 분을 기다리는 스킬이라, 알린 뒤에 몬스터가 나타나도 저절로 나가지 않는다.
    expect(combat.flush(2100)).toBeNull();
  });

  it('몬스터가 나타나도 다시 눌러야 나간다', () => {
    const { world, combat } = enter(Glaive);
    combat.skill(ULTIMATE, 2000);
    receive(world, 2050, inkRabbit(20, 5));
    expect(combat.flush(2100)).toBeNull();
    expect(combat.skill(ULTIMATE, 2200)).toEqual(cast(Glaive));
  });

  it.each([
    [SCREEN.x, 0, true], [SCREEN.x + 1, 0, false], [0, SCREEN.y, true], [0, SCREEN.y + 1, false],
  ])('가로 %i칸, 세로 %i칸 떨어진 몬스터에 닿는지: %s', (dx, dy, reaches) => {
    const { combat } = enter(Glaive, inkRabbit(20, dx, dy));
    expect(combat.skill(ULTIMATE, 2000)).toEqual(reaches ? cast(Glaive) : NO_TARGET);
  });

  it('작은 화면에서 몬스터가 화면 밖에만 있으면 보내지 않고, 가장자리에 걸치면 보낸다', () => {
    const { combat, world } = enter(Glaive, inkRabbit(20, 8), inkRabbit(21, 0, -13));
    // 360×740의 전화기.
    world.effects.view = { x: 5.6, y: 11.6, calm: false };
    expect(combat.skill(ULTIMATE, 2000)).toEqual(NO_TARGET);
    receive(world, 2100, inkRabbit(22, -6));
    expect(combat.skill(ULTIMATE, 2200)).toEqual(cast(Glaive));
  });

  it('제자리로 돌아가느라 맞지 않는 몬스터뿐이면 보내지 않는다', () => {
    const { combat, world } = enter(Glaive, inkRabbit(20, 2));
    monsterOf(world, 20).evadingUntil = 3000;
    expect(combat.skill(ULTIMATE, 2000)).toEqual(NO_TARGET);
    expect(combat.skill(ULTIMATE, 3000)).toEqual(cast(Glaive));
  });
});
