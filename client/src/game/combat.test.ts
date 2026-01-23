import { beforeEach, describe, expect, it } from 'vitest';
import { Dir, RejectCode, type ServerMsg } from '../net/protocol';
import { Combat, Refusal } from './combat';
import { FIELD, inkDrop, monsterOf, receive, stats, worldWith } from './testing';
import type { World } from './world';

const SWORDSMAN = 0;
const MAGE = 1;
const { x, y } = FIELD;

const refused = (reason: number) => ({ type: 'Refused', reason });
const attack = (target: number) => ({ type: 'Attack', target });
const cooldown = (slot: number, ms: number): ServerMsg => ({ type: 'Cooldown', slot, ms });
const moved = (id: number, dx: number): ServerMsg => ({
  type: 'Moves', moves: [{ id, x: x + dx, y, dir: Dir.Right }],
});

let world: World;
let combat: Combat;
const enterAs = (job: number, ...msgs: ServerMsg[]) => {
  world = worldWith(job, ...msgs);
  combat = new Combat(world);
};

describe('기본 공격', () => {
  beforeEach(() => enterAs(SWORDSMAN, inkDrop(21, 3), inkDrop(20, 1)));

  it('고른 것이 없으면 사거리 안의 가장 가까운 몬스터를 골라 그쪽을 본다', () => {
    expect(combat.attack(2000)).toEqual(attack(20));
    expect(combat.target?.id).toBe(20);
    expect(world.me.dir).toBe(Dir.Right);
    expect(world.self).toMatchObject({ attackAt: 2000, attackDir: Dir.Right });
  });

  it('누르고 있으면 프레임 간격과 상관없이 1초에 한 번씩 때린다', () => {
    const sent: number[] = [];
    for (let now = 2000; now < 12_000; now += 1000 / 60) if (combat.attack(now)) sent.push(now);
    expect(sent).toHaveLength(10);
    expect(sent.at(-1)! - sent[0]!).toBeLessThan(9000 + 20);
  });

  it('저절로 고른 몬스터가 멀어지면 가까운 것으로 바꾼다', () => {
    combat.attack(2000);
    receive(world, 2500, moved(20, 5), moved(21, 1));
    expect(combat.attack(3500)).toEqual(attack(21));
  });

  it('직접 고른 몬스터는 멀어도 바꾸지 않고, 풀면 다시 가까운 것을 고른다', () => {
    combat.select(monsterOf(world, 21));
    expect(combat.attack(2000)).toEqual(refused(Refusal.TargetFar));
    expect(combat.target?.id).toBe(21);
    combat.select(null);
    expect(combat.attack(2000)).toEqual(attack(20));
  });

  it('저절로 고른 몬스터를 두고 떠나면 놓고, 직접 고른 것은 놓지 않는다', () => {
    combat.attack(2000);
    receive(world, 2500, moved(20, 10));
    expect(combat.target?.id).toBe(20);
    receive(world, 3000, moved(20, 11));
    expect(combat.target).toBeNull();
    combat.select(monsterOf(world, 20));
    expect(combat.target?.id).toBe(20);
  });

  it('방금 움직인 몬스터는 한 칸 더 봐준다', () => {
    receive(world, 2000, { type: 'Leave', ids: [21] }, moved(20, 2));
    expect(combat.attack(2100)).toEqual(attack(20));
    combat.apply({ type: 'Reject', code: 0 }, 2100);
    expect(combat.attack(3500)).toEqual(refused(Refusal.NoTarget));
  });

  it('서버가 걸음을 확인하기 전에는 새 자리에서 때리지 않는다', () => {
    receive(world, 1500, { type: 'Leave', ids: [20] });
    world.me.step(Dir.Right, 2000);
    world.me.step(Dir.Right, 2300);
    expect(combat.attack(2400)).toEqual(refused(Refusal.NoTarget));
    world.me.ack(1, x + 1, y, true, 2410);
    world.me.ack(2, x + 2, y, true, 2450);
    expect(combat.attack(2460)).toEqual(attack(21));
  });

  it('마을 안이거나 쓰러져 있으면 보내지 않는다', () => {
    world.me.teleport(128, 128);
    expect(combat.attack(2000)).toEqual(refused(Refusal.NotInTown));
    world.me.teleport(x, y);
    world.self!.dead = true;
    expect(combat.attack(2000)).toBeNull();
    expect(combat.skill(0, 2000)).toBeNull();
  });

  it('죽은 몬스터의 번호를 이어받은 몬스터는 고른 것이 아니다', () => {
    combat.select(monsterOf(world, 20));
    receive(world, 2000, { type: 'Death', id: 20 }, inkDrop(20, 6));
    expect(combat.target).toBeNull();
    expect(combat.attack(2000)).toEqual(refused(Refusal.NoTarget));
  });
});

describe('거절', () => {
  beforeEach(() => enterAs(SWORDSMAN, inkDrop(20, 1), inkDrop(21, 1, 1)));

  it('때릴 수 없는 몬스터라고 하면 한동안 다른 것을 고른다', () => {
    combat.attack(2000);
    expect(combat.rejected(RejectCode.NotFound, 2100)).toBe(false);
    expect(combat.attack(2200)).toBeNull();
    expect(combat.attack(2400)).toEqual(attack(21));
    receive(world, 2500, { type: 'Death', id: 21 });
    expect(combat.attack(3500)).toEqual(refused(Refusal.NoTarget));
    expect(combat.attack(5200)).toEqual(attack(20));
  });

  it('누르고 있으면 풀릴 일은 알리지 않고, 직접 고른 대상의 일은 알린다', () => {
    combat.attack(2000);
    expect(combat.rejected(RejectCode.Cooldown, 2100)).toBe(false);
    expect(combat.rejected(RejectCode.OutOfRange, 2100)).toBe(false);
    expect(combat.rejected(RejectCode.NotInTown, 2100)).toBe(true);
    combat.select(monsterOf(world, 20));
    expect(combat.rejected(RejectCode.OutOfRange, 2100)).toBe(true);
    combat.skill(0, 2100);
    expect(combat.rejected(RejectCode.Cooldown, 2200)).toBe(true);
  });
});

describe('스킬', () => {
  beforeEach(() => enterAs(MAGE, inkDrop(20, 4)));

  it('대상을 골라 쓰고, 기본 공격도 잠시 쉰다', () => {
    expect(combat.skill(0, 2000)).toEqual({ type: 'Skill', slot: 0, target: 20 });
    expect(combat.attack(2400)).toBeNull();
    expect(combat.attack(2500)).toEqual(attack(20));
  });

  it('재사용 대기는 서버가 받아들인 때부터 센다', () => {
    combat.skill(0, 2000);
    expect(combat.cooldowns[0]).toBeNull();
    expect(combat.skill(0, 2050)).toBeNull();
    combat.apply(cooldown(0, 4000), 2150);
    expect(combat.cooldowns[0]).toEqual({ start: 2150, ms: 4000 });
    expect(combat.skill(0, 5900)).toEqual(refused(Refusal.Cooldown));
    // 서버가 2틱은 기다려 준다.
    expect(combat.skill(0, 5950)).toMatchObject({ type: 'Skill' });
  });

  it('답이 사라져도 다시 쓸 수 있고, 거절되면 바로 다시 쓸 수 있다', () => {
    combat.skill(0, 2000);
    expect(combat.skill(0, 3000)).not.toBeNull();
    combat.rejected(RejectCode.OutOfRange, 3100);
    expect(combat.skill(0, 3110)).not.toBeNull();
  });

  it('레벨, 마력, 사거리, 마을 조건을 미리 본다', () => {
    expect(combat.skill(1, 2000)).toEqual(refused(Refusal.SkillLocked));
    receive(world, 2000, stats({ level: 12, mp: 19 }));
    expect(combat.skill(2, 2000)).toEqual(refused(Refusal.NotEnoughMp));
    receive(world, 2100, stats({ level: 12, mp: 60 }), { type: 'Leave', ids: [20] });
    expect(combat.skill(1, 2100)).toEqual(refused(Refusal.NoTarget));
    world.me.teleport(128, 128);
    expect(combat.skill(1, 2100)).toEqual(refused(Refusal.NotInTown));
    // 치유는 공격이 아니라 마을에서도 되고, 대상이 없다.
    expect(combat.skill(2, 2100)).toEqual({ type: 'Skill', slot: 2, target: 0 });
  });

  it('다시 접속하면 재사용 대기 표시를 지운다', () => {
    combat.apply(cooldown(0, 4000), 2000);
    combat.apply({ type: 'Welcome' } as ServerMsg, 2100);
    expect(combat.cooldowns).toEqual([null, null, null]);
  });
});

describe('다음 대상', () => {
  const next = () => {
    combat.selectNext(() => true);
    return combat.target?.id;
  };

  it('가까운 것부터 차례로 고르고, 다 돌면 처음으로 간다', () => {
    enterAs(SWORDSMAN, inkDrop(23, 6), inkDrop(21, 2), inkDrop(22, 0, 2), inkDrop(20, 9));
    expect([next(), next(), next(), next(), next()]).toEqual([21, 22, 23, 20, 21]);
  });

  it('화면 밖의 것은 고르지 않고, 없으면 그대로 비운다', () => {
    enterAs(SWORDSMAN, inkDrop(20, 1), inkDrop(21, 9));
    combat.selectNext(({ motion }) => motion.x > x + 5);
    expect(combat.target?.id).toBe(21);
    combat.selectNext(() => false);
    expect(combat.target).toBeNull();
  });
});
