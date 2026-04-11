import { describe, expect, it } from 'vitest';
import { HitKind, type ServerMsg, StatusKind } from '../net/protocol';
import { SKILLS, WEAPONS } from './data';
import { FX } from './fx';
import { MAX_RAINERS, dropDelay, rainersNear } from './rain';
import { FIELD, ME, Weapon, inkRabbit, monsterOf, receive, visitor, worldWith } from './testing';
import type { World } from './world';

const { Glaive, Katana, Orb } = Weapon;
const SwordShield = WEAPONS.find(({ key }) => key === 'sword_shield')!.id;
const { x, y } = FIELD;

const skillId = (key: string) => [...SKILLS.values()].find((skill) => skill.key === key)!.id;
const cast = (src: number, key: string): ServerMsg => ({ type: 'SkillFx', src, skill: skillId(key), x, y });
const blow = (src: number, dst: number, hp_pct = 0): ServerMsg => ({
  type: 'Hit', src, dst, amount: 300, kind: HitKind.Skill, hp_pct,
});
const rain = (id: number, ms = 10_000): ServerMsg => ({
  type: 'Status', id, status: StatusKind.rain, value: 0, ms, src: id,
});
const texts = ({ effects }: World, tone: string) => effects.texts.filter((text) => text.tone === tone);
const drawn = ({ effects }: World, kind: string) => effects.list.filter((effect) => effect.kind === kind);
/** 번호가 100부터인 먹물 토끼 `count`마리. */
const flock = (count: number) =>
  Array.from({ length: count }, (_, i) => inkRabbit(100 + i, (i % 20) - 10, Math.floor(i / 20) * 3 - 6));

describe('필살기로 한꺼번에 쓰러뜨리기', () => {
  const sweep = (count: number) => {
    const world = worldWith(Glaive, ...flock(count));
    const ids = Array.from({ length: count }, (_, i) => 100 + i);
    receive(
      world, 2000, cast(ME, 'glaive_ultimate'),
      { type: 'Hit', src: ME, dst: ME, amount: 303, kind: HitKind.OverTime, hp_pct: 10 },
      ...ids.map((id) => blow(ME, id)),
      ...ids.map((id): ServerMsg => ({ type: 'Death', id })),
      ...ids.map((): ServerMsg => ({ type: 'Reward', exp: 30, gold: 5, help: false })),
    );
    return world;
  };

  it('마흔 마리를 쓰러뜨려도 보상은 마지막 하나가 쓰러질 때 한 줄로 뜬다', () => {
    const world = sweep(40);
    const gained = texts(world, 'gained');
    expect(gained.map(({ text }) => text)).toEqual(['+1,200 경험치 +200 골드']);
    expect(gained[0]!.start).toBe(Math.max(...world.fallen.map(({ at }) => at)));
  });

  it('여럿이 맞으면 숫자를 작게 띄우고, 줄어든 내 체력은 밀려나지 않는다', () => {
    const world = sweep(40);
    expect(texts(world, 'strong')).toEqual([]);
    expect(texts(world, 'swept').length).toBeGreaterThan(20);
    expect(texts(world, 'taken').map(({ text }) => text)).toEqual(['-303']);
    expect(world.effects.texts.length).toBeLessThanOrEqual(40);
  });

  it('몇 마리만 맞으면 다른 스킬처럼 크게 띄운다', () => {
    const world = sweep(8);
    expect(texts(world, 'strong')).toHaveLength(8);
    expect(texts(world, 'swept')).toEqual([]);
  });

  it('맞은 몬스터마다 그림이 닿을 때 번쩍이고 쓰러진다', () => {
    const world = sweep(40);
    expect(drawn(world, 'hit')).toHaveLength(40);
    const starts = world.fallen.map(({ at }) => at);
    expect(world.fallen.every(({ monster, at }) => monster.hurtAt === at)).toBe(true);
    expect(new Set(starts).size).toBeGreaterThan(5);
    expect(Math.max(...starts)).toBeLessThan(3000);
  });

  it('칼과 방패는 광선이 터진 뒤에 맞은 몬스터마다 빛의 십자를 꽂는다', () => {
    const world = worldWith(SwordShield, ...flock(12));
    const ids = [...world.entities.keys()];
    receive(world, 2000, cast(ME, 'guard_ultimate'), ...ids.map((id) => blow(ME, id)));
    const bursts = 2000 + (FX.beam.ms * 2) / FX.beam.frames;
    const glints = drawn(world, 'glint');
    expect(glints).toHaveLength(12);
    expect(drawn(world, 'hit')).toEqual([]);
    for (const { start, faint } of glints) {
      expect(faint).toBe(false);
      expect(start).toBeGreaterThanOrEqual(bursts);
      expect(start).toBeLessThan(bursts + 100);
    }
    // 피해 숫자도 십자가 꽂히는 때에 뜬다.
    expect(texts(world, 'swept').map(({ start }) => start).sort()).toEqual(glints.map(({ start }) => start).sort());
  });

  it('카타나는 숨을 고른 뒤 모두 함께 쓰러뜨린다', () => {
    const world = worldWith(Katana, ...flock(12));
    const ids = [...world.entities.keys()];
    receive(
      world, 2000, cast(ME, 'katana_ultimate'), ...ids.map((id) => blow(ME, id)),
      ...ids.map((id): ServerMsg => ({ type: 'Death', id })),
    );
    expect(new Set(world.fallen.map(({ at }) => at)).size).toBe(1);
    expect(world.fallen[0]!.at).toBeGreaterThan(2200);
  });
});

describe('독의 비', () => {
  it('내 비의 피해는 스킬을 쓰지 않은 틱에도 작은 숫자와 독으로 그린다', () => {
    const world = worldWith(Orb, inkRabbit(20, 3));
    receive(world, 2000, cast(ME, 'orb_ultimate'), blow(ME, 20, 60), rain(ME));
    receive(world, 3000, blow(ME, 20, 40));
    expect(monsterOf(world, 20).hpPct).toBe(40);
    expect(texts(world, 'swept').map(({ text }) => text)).toEqual(['300']);
    expect(drawn(world, 'poison').at(-1)).toMatchObject({ start: 3000 + dropDelay(20), faint: false });
  });

  it('비가 내리는 동안 무기를 바꿔 쓴 스킬은 비가 아니라 그 스킬로 그린다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1));
    receive(world, 2000, rain(ME));
    receive(world, 2500, cast(ME, 'katana_flurry'), blow(ME, 20, 60));
    expect(texts(world, 'strong').map(({ text }) => text)).toEqual(['300!']);
  });

  it('비가 그친 뒤에는 비로 그리지 않는다', () => {
    const world = worldWith(Orb, inkRabbit(20, 3));
    receive(world, 2000, rain(ME));
    receive(world, 3000, rain(ME, 0));
    receive(world, 3100, blow(ME, 20, 60));
    expect(drawn(world, 'poison')).toEqual([]);
  });

  it('남의 비는 가까운 셋까지만 그리고, 맞은 몬스터의 체력은 모두 줄인다', () => {
    const far = [8, 9, 10, 11, 12];
    const world = worldWith(Katana, ...far.map((id, i) => visitor(id, i + 1, Orb)), inkRabbit(20, 1));
    receive(world, 2000, ...far.map((id) => rain(id)));
    expect(rainersNear(world, 2000).map(({ id }) => id)).toEqual(far.slice(0, MAX_RAINERS));
    receive(world, 3000, blow(12, 20, 70));
    expect(monsterOf(world, 20).hpPct).toBe(70);
    expect(drawn(world, 'poison')).toEqual([]);
    receive(world, 3100, blow(8, 20, 50));
    expect(drawn(world, 'poison')).toMatchObject([{ faint: true }]);
    // 남이 준 피해는 숫자로 띄우지 않는다.
    expect(world.effects.texts).toEqual([]);
  });

  it('시간이 다 되면 저절로 그친 것으로 본다', () => {
    const world = worldWith(Katana, visitor(8, 1, Orb));
    receive(world, 2000, rain(8, 10_000));
    expect(rainersNear(world, 11_900)).toHaveLength(1);
    expect(rainersNear(world, 12_000)).toEqual([]);
  });
});

describe('남의 필살기', () => {
  it('마흔 명이 함께 써도 남의 그림은 정해진 수까지만 쌓이고, 내 필살기의 그림은 밀려나지 않는다', () => {
    const others = Array.from({ length: 40 }, (_, i) => 30 + i);
    const world = worldWith(Glaive, ...others.map((id) => visitor(id, -1, Glaive)));
    const mine = () => world.effects.list.filter(({ faint }) => !faint).length;
    receive(world, 2000, cast(ME, 'glaive_ultimate'));
    const before = mine();
    receive(world, 2100, ...others.map((id) => cast(id, 'twin_ultimate')));
    expect(before).toBeGreaterThan(10);
    expect(mine()).toBe(before);
    expect(world.effects.list.length).toBeLessThanOrEqual(120);
  });

  it('쓴 사람이 보이지 않으면 화면 전체 필살기는 그리지 않는다', () => {
    const world = worldWith(Glaive);
    receive(world, 2000, cast(999, 'glaive_ultimate'), cast(999, 'orb_ultimate'));
    expect(world.effects.list).toEqual([]);
  });
});
