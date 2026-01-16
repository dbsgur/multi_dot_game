import { describe, expect, it } from 'vitest';
import { Dir, HitKind, PlayerFlag, type ServerMsg, StatusKind } from '../net/protocol';
import { FIELD, ME, inkDrop, monsterOf, receive, stats, welcome, worldWith } from './testing';
import type { World } from './world';

const SWORDSMAN = 0;
const MAGE = 1;
const { x, y } = FIELD;

const hit = (src: number, dst: number, hp_pct: number, kind: number = HitKind.Normal): ServerMsg => ({
  type: 'Hit', src, dst, amount: 8, kind, hp_pct,
});
const enter = (id: number, flags = 0): ServerMsg => ({
  type: 'EnterPlayer', id, x: x - 1, y, dir: Dir.Down, job: SWORDSMAN, level: 3, hp_pct: 100,
  weapon: 0, flags, name: `손님${id}`,
});
const texts = ({ effects }: World) => effects.texts.map(({ text, tone }) => [text, tone]);
const kinds = ({ effects }: World) => effects.list.map(({ kind }) => kind);

describe('싸움을 화면 상태로 옮기기', () => {
  it('때린 쪽은 상대를 보고 맞은 쪽은 체력이 준다', () => {
    const world = worldWith(SWORDSMAN, enter(8), inkDrop(20, 1));
    receive(world, 2000, hit(8, 20, 60));
    expect(monsterOf(world, 20)).toMatchObject({ hpPct: 60, hurtAt: 2000 });
    expect(world.entities.get(8)).toMatchObject({ attackAt: 2000, attackDir: Dir.Right });
    expect(kinds(world)).toEqual(['slash']);
    // 남이 준 피해까지 숫자로 띄우면 내 것을 찾을 수 없다.
    expect(texts(world)).toEqual([]);
  });

  it('내가 준 피해, 스킬, 받은 피해를 다른 모양으로 띄운다', () => {
    const world = worldWith(SWORDSMAN, inkDrop(20, 1));
    receive(world, 2000, hit(ME, 20, 60), hit(ME, 20, 30, HitKind.Skill), hit(20, ME, 90));
    expect(texts(world)).toEqual([['8', 'dealt'], ['8!', 'strong'], ['-8', 'taken']]);
  });

  it('한쪽만 아는 번호면 아는 쪽만 고치고, 모르는 번호는 무시한다', () => {
    const world = worldWith(SWORDSMAN, inkDrop(20, 1));
    receive(
      world, 2000, hit(999, 20, 40), hit(20, 998, 40), hit(999, 998, 1),
      { type: 'Death', id: 999 }, { type: 'LevelUp', id: 999, level: 2 },
      { type: 'Status', id: 999, status: StatusKind.Frozen, ms: 100 },
      { type: 'SkillFx', src: 999, skill: 6, x, y }, { type: 'SkillFx', src: ME, skill: 99, x, y },
    );
    expect(monsterOf(world, 20).hpPct).toBe(40);
    expect(kinds(world)).toEqual([]);
  });

  it('술사의 공격은 불티가 닿을 때 맞은 것으로 보인다', () => {
    const world = worldWith(MAGE, inkDrop(20, 4));
    receive(world, 2000, hit(ME, 20, 0), { type: 'Death', id: 20 });
    const [spark, blow] = world.effects.list;
    expect(spark).toMatchObject({ kind: 'spark', start: 2000, x, dx: 4 });
    expect(blow).toMatchObject({ kind: 'hit', start: spark!.end });
    expect(world.effects.texts[0]!.start).toBe(spark!.end);
    expect(world.fallen).toMatchObject([{ at: spark!.end }]);
  });

  it('죽은 몬스터는 Leave 없이 사라지고, 같은 번호로 새 몬스터가 온다', () => {
    const world = worldWith(SWORDSMAN, inkDrop(20, 1));
    const first = monsterOf(world, 20);
    receive(world, 2000, hit(ME, 20, 0), { type: 'Death', id: 20 }, inkDrop(20, 3));
    expect(first.dead).toBe(true);
    expect(world.fallen.map(({ monster }) => monster)).toEqual([first]);
    expect(monsterOf(world, 20)).toMatchObject({ dead: false, hpPct: 100 });
    expect(monsterOf(world, 20)).not.toBe(first);
  });

  it('저절로 회복한 것은 막대만 채우고, 치유 스킬은 숫자와 그림을 보인다', () => {
    const world = worldWith(MAGE, enter(8));
    receive(world, 2000, hit(8, 8, 50, HitKind.Heal), hit(ME, ME, 60, HitKind.Heal));
    expect(world.entities.get(8)!.hpPct).toBe(50);
    expect([texts(world), kinds(world)]).toEqual([[], []]);
    receive(
      world, 3000, { type: 'SkillFx', src: ME, skill: 6, x, y },
      hit(ME, ME, 85, HitKind.Heal), hit(ME, 8, 75, HitKind.Heal),
    );
    expect(texts(world)).toEqual([['+8', 'healed'], ['+8', 'healed']]);
    expect(world.effects.list.map(({ owner }) => owner?.id)).toEqual([ME, 8]);
  });

  it('묶임과 철벽은 알려 준 시간만큼 이어진다', () => {
    const world = worldWith(SWORDSMAN, inkDrop(20, 1));
    receive(
      world, 2000, { type: 'Status', id: 20, status: StatusKind.Frozen, ms: 2000 },
      { type: 'Status', id: ME, status: StatusKind.Guard, ms: 10_000 },
    );
    expect(monsterOf(world, 20).frozenUntil).toBe(4000);
    expect(world.self!.guardUntil).toBe(12_000);
  });

  it('끝난 이펙트를 치우고 아무리 몰려도 쌓이지 않는다', () => {
    const world = worldWith(SWORDSMAN, enter(8), inkDrop(20, 1));
    for (let i = 0; i < 1000; i++) receive(world, 2000, hit(8, 20, 60), hit(ME, 20, 60));
    expect(world.effects.list.length).toBeLessThanOrEqual(160);
    expect(world.effects.texts.length).toBeLessThanOrEqual(40);
    receive(world, 9000, hit(8, 20, 60));
    expect(world.effects.list).toHaveLength(1);
  });
});

describe('죽음과 부활', () => {
  const death: ServerMsg = { type: 'Death', id: ME };
  const back: ServerMsg = { type: 'Teleport', id: ME, x: 128, y: 128 };

  it('쓰러지면 잃은 경험치를 알고, 순간이동하면 깨어난다', () => {
    const world = worldWith(SWORDSMAN, inkDrop(20, 1));
    receive(world, 2000, stats({ level: 3, exp: 100, hp: 5 }));
    receive(world, 3000, hit(20, ME, 0), death, stats({ level: 3, exp: 95, hp: 0 }));
    expect(world.self).toMatchObject({ dead: true, hpPct: 0 });
    expect(world.death).toEqual({ at: 3000, lostExp: 5 });
    receive(world, 6000, back, stats({ level: 3, exp: 95 }));
    expect(world.self).toMatchObject({ dead: false, hpPct: 100 });
    expect(world.death).toBeNull();
    expect(world.me.pose(6000)).toMatchObject({ x: 128, y: 128 });
  });

  it('쓰러진 틱에 얻은 경험치는 잃은 양에서 빼지 않는다', () => {
    const world = worldWith(SWORDSMAN);
    const reward: ServerMsg = { type: 'Reward', exp: 11, gold: 0 };
    receive(world, 2000, stats({ level: 3, exp: 100 }));
    receive(world, 3000, death, reward, stats({ level: 3, exp: 106, hp: 0 }));
    expect(world.death!.lostExp).toBe(5);
  });

  it('남은 쓰러진 자리에 있다가 순간이동하면 깨어난다', () => {
    const world = worldWith(SWORDSMAN, enter(8), enter(9, PlayerFlag.Dead));
    receive(world, 2000, { type: 'Death', id: 8 });
    expect(world.entities.get(8)).toMatchObject({ dead: true, hpPct: 0 });
    expect(world.entities.get(9)!.dead).toBe(true);
    receive(world, 5000, { type: 'Teleport', id: 8, x: 128, y: 128 });
    expect(world.entities.get(8)).toMatchObject({ dead: false, hpPct: 100 });
  });

  it('쓰러진 채 끊겼다 다시 들어오면 깨끗한 상태로 시작한다', () => {
    const world = worldWith(SWORDSMAN, inkDrop(20, 1));
    receive(world, 2000, hit(20, ME, 0), death, stats({ hp: 0 }));
    const again = worldWith(SWORDSMAN);
    receive(world, 9000, welcome(SWORDSMAN), stats());
    expect(world.self).toEqual(again.self);
    expect([world.death, world.entities.size, world.effects.texts.length]).toEqual([null, 0, 0]);
  });
});

