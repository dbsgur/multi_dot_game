import { beforeEach, describe, expect, it } from 'vitest';
import {
  CooldownKey, Dir, HitKind, RejectCode, type ServerMsg, Slot, StatusKind,
} from '../net/protocol';
import { Combat, Refusal } from './combat';
import { skillsOf } from './data';
import { bandOf } from './focus';
import {
  FIELD, ME, TOWN, Weapon, focus, holding, inkRabbit, monsterOf, receive, spare, stats, visitor, wall, weaponItem,
  welcome, worldWith,
} from './testing';
import type { World } from './world';

const { Glaive, Katana, Staff, Bow, Orb, Beads } = Weapon;
const { x, y } = FIELD;

const refused = (reason: number) => ({ type: 'Refused', reason });
const attack = (target: number) => ({ type: 'Attack', target });
const cast = (kind: number, slot: number, target: number) => ({
  type: 'Skill', skill: skillsOf(kind)[slot]!.id, target,
});
const struckBy = (id: number, kind: number = HitKind.Normal): ServerMsg => ({
  type: 'Hit', src: id, dst: ME, amount: 5, kind, hp_pct: 80,
});
const moved = (id: number, dx: number): ServerMsg => ({
  type: 'Moves', moves: [{ id, x: x + dx, y, dir: Dir.Right }],
});

let world: World;
let combat: Combat;
const enterAs = (kind: number, ...msgs: ServerMsg[]) => {
  world = worldWith(kind, ...msgs);
  combat = new Combat(world);
};
/** 접속하면 아래를 보고 선다. 걷지 않고 돌아선 것처럼 `dir`을 보게 한다. */
const look = (dir: number) => {
  world.me.dir = dir;
};
/** 서버의 말을 세계와 싸움이 함께 듣는다. */
const hear = (now: number, ...msgs: ServerMsg[]) => {
  receive(world, now, ...msgs);
  for (const msg of msgs) combat.apply(msg, now);
};
const accept = (kind: number, slot: number, now: number) => {
  const { id, cooldown_ms } = skillsOf(kind)[slot]!;
  hear(now, { type: 'Cooldown', skill: id, ms: cooldown_ms });
};

describe('기본 공격', () => {
  beforeEach(() => enterAs(Katana, inkRabbit(21, 3), inkRabbit(20, 1)));

  it('고른 것이 없으면 사거리 안의 가장 가까운 몬스터를 골라 그쪽을 본다', () => {
    expect(combat.attack(2000)).toEqual(attack(20));
    expect(combat.target?.id).toBe(20);
    expect(world.me.dir).toBe(Dir.Right);
    expect(world.self).toMatchObject({ attackAt: 2000, attackDir: Dir.Right });
  });

  it.each([[Katana, 1], [Glaive, 2], [Staff, 5], [Bow, 6]])(
    '%i번 무기는 %i칸까지 닿는다',
    (kind, range) => {
      enterAs(kind, inkRabbit(20, range));
      expect(combat.attack(2000)).toEqual(attack(20));
      enterAs(kind, inkRabbit(20, range + 1));
      expect(combat.attack(2000)).toEqual(refused(Refusal.NoTarget));
    },
  );

  it('누르고 있으면 프레임 간격과 상관없이 무기의 간격마다 때린다', () => {
    const count = (until: number) => {
      let sent = 0;
      for (let now = 2000; now < until; now += 1000 / 60) if (combat.attack(now)) sent += 1;
      return sent;
    };
    // 카타나는 0.9초마다.
    expect(count(11_000)).toBe(10);
  });

  it('공격 속도가 오르면 틱에 맞춰 올림한 간격으로 때린다', () => {
    receive(world, 2000, {
      type: 'Status', id: ME, status: StatusKind.haste, value: 25, ms: 9000, src: ME,
    });
    combat.attack(2000);
    expect(combat.attack(2690)).toBeNull();
    expect(combat.attack(2700)).toEqual(attack(20));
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
    world.me.teleport(TOWN.x, TOWN.y);
    expect(combat.attack(2000)).toEqual(refused(Refusal.NotInTown));
    world.me.teleport(x, y);
    world.self!.dead = true;
    expect(combat.attack(2000)).toBeNull();
    expect(combat.skill(0, 2000)).toBeNull();
  });

  it('죽은 몬스터의 번호를 이어받은 몬스터는 고른 것이 아니다', () => {
    combat.select(monsterOf(world, 20));
    receive(world, 2000, { type: 'Death', id: 20 }, inkRabbit(20, 6));
    expect(combat.target).toBeNull();
    expect(combat.attack(2000)).toEqual(refused(Refusal.NoTarget));
  });
});

describe('고른 몬스터가 멀 때', () => {
  const FAR = 30;
  beforeEach(() => {
    enterAs(Katana, inkRabbit(FAR, 7), inkRabbit(21, 1), inkRabbit(20, 1, 1), stats({ mp: 99 }));
    combat.select(monsterOf(world, FAR));
  });

  it('나를 때린 몬스터가 닿으면 그것을 때리고, 고른 것은 그대로 둔다', () => {
    hear(2000, struckBy(20));
    expect(combat.attack(2100)).toEqual(attack(20));
    expect(combat.target?.id).toBe(FAR);
    expect(combat.skill(0, 3000)).toEqual(cast(Katana, 0, 20));
    expect(combat.target?.id).toBe(FAR);
    expect(combat.isFar(skillsOf(Katana)[0]!, 3000)).toBe(false);
  });

  it('여럿이 때렸으면 가까운 것을, 막은 것도 때린 것으로 친다', () => {
    enterAs(Glaive, inkRabbit(FAR, 7), inkRabbit(20, 2), inkRabbit(21, 1));
    combat.select(monsterOf(world, FAR));
    hear(2000, struckBy(20), struckBy(21, HitKind.Blocked));
    expect(combat.attack(2100)).toEqual(attack(21));
  });

  it('때린 지 3초가 지났거나, 닿지 않거나, 돌아가는 몬스터면 지금처럼 알린다', () => {
    hear(2000, struckBy(20));
    expect(combat.attack(5010)).toEqual(refused(Refusal.TargetFar));
    hear(6000, struckBy(20));
    receive(world, 6000, moved(20, 3));
    expect(combat.attack(6500)).toEqual(refused(Refusal.TargetFar));
    hear(7000, struckBy(21));
    combat.attack(7000);
    combat.rejected(RejectCode.NotFound, 7100);
    expect(combat.attack(7500)).toEqual(refused(Refusal.TargetFar));
    expect(combat.target?.id).toBe(FAR);
  });

  it('나를 때리지 않은 몬스터와 회복시킨 사람은 때리지 않는다', () => {
    hear(2000, visitor(8, 1), struckBy(8, HitKind.Heal), { ...struckBy(20), dst: 8 } as ServerMsg);
    expect(combat.attack(2100)).toEqual(refused(Refusal.TargetFar));
  });

  it('전념을 이어 가다 바꿔 든 무기로는 고르지 않은 것을 때리지 않는다', () => {
    hear(2000, stats({ level: 7, mp: 99 }), focus(bandOf(Glaive)), struckBy(20));
    expect(combat.attack(2100)).toEqual(refused(Refusal.TargetFar));
    hear(2200, focus(bandOf(Katana)));
    expect(combat.attack(2300)).toEqual(attack(20));
  });
});

describe('맞힐 것이 없을 때 누른 스킬', () => {
  beforeEach(() => {
    enterAs(Katana, inkRabbit(20, 3), stats({ level: 7, mp: 99 }));
    look(Dir.Right);
  });
  const comes = (at: number) => receive(world, at, moved(20, 1));

  it('기다리지 않고 대상 없이 바로 나가고, 바라보는 쪽으로 휘두른다', () => {
    expect(combat.skill(0, 2000)).toEqual(cast(Katana, 0, 0));
    expect(world.self).toMatchObject({ attackAt: 2000, attackDir: Dir.Right });
    expect(combat.rest).toEqual({ start: 2000, ms: 700 });
    // 이미 나갔으므로 그 뒤에 닿아도 또 나가지 않는다.
    comes(2100);
    expect(combat.flush(2100)).toBeNull();
  });

  it('쉬는 것이 끝났을 때 멀어져 있으면 허공에 나간다', () => {
    comes(1000);
    combat.attack(1000);
    expect(combat.skill(0, 1000)).toEqual(cast(Katana, 0, 20));
    expect(combat.skill(1, 1200)).toBeNull();
    receive(world, 1300, moved(20, 5));
    expect(combat.flush(1650)).toEqual(cast(Katana, 1, 0));
    expect(combat.flush(1660)).toBeNull();
  });

  it('고른 몬스터가 멀어도 나가고, 고른 것은 그대로 둔다', () => {
    combat.select(monsterOf(world, 20));
    expect(combat.skill(0, 2000)).toEqual(cast(Katana, 0, 0));
    expect(combat.target?.id).toBe(20);
    enterAs(Staff, inkRabbit(20, 7), stats({ mp: 99 }));
    combat.select(monsterOf(world, 20));
    expect(combat.skill(0, 2000)).toEqual(cast(Staff, 0, 0));
    expect(combat.target?.id).toBe(20);
  });

  it('전념을 이어 가다 바꿔 든 무기로도 누르면 나간다', () => {
    hear(1900, focus(bandOf(Glaive)));
    expect(combat.skill(0, 2000)).toEqual(cast(Katana, 0, 0));
  });

  it('마을에서는 허공에도 쓰지 못한다', () => {
    world.me.teleport(TOWN.x, TOWN.y);
    expect(combat.skill(0, 2000)).toEqual(refused(Refusal.NotInTown));
  });
});

describe('거절', () => {
  beforeEach(() => enterAs(Katana, inkRabbit(20, 1), inkRabbit(21, 1, 1)));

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
  beforeEach(() => enterAs(Staff, inkRabbit(20, 4)));

  it('손에 든 무기의 스킬을 숫자 키 순서대로 쓴다', () => {
    receive(world, 1500, stats({ level: 10, mp: 99 }), focus(bandOf(Staff), { [Staff]: 1 }));
    // 4번 키는 전념 1로 여는 스킬이다.
    expect(combat.skill(3, 2000)).toEqual(cast(Staff, 3, 20));
    expect(skillsOf(Staff)[3]!.unlock).toBe('focus1');
    expect(combat.skill(8, 3000)).toEqual(refused(Refusal.SkillLocked));
    expect(combat.skill(10, 3000)).toBeNull();
  });

  it('쓰고 나면 0.7초 동안 다른 스킬과 기본 공격을 모두 쉰다', () => {
    receive(world, 1500, stats({ mp: 99 }));
    combat.skill(0, 2000);
    expect(combat.rest).toEqual({ start: 2000, ms: 700 });
    expect(combat.attack(2690)).toBeNull();
    expect(combat.attack(2700)).toEqual(attack(20));
  });

  it('쉬는 동안 누른 스킬은 쉬는 것이 끝나면 하나만 나간다', () => {
    receive(world, 1500, stats({ level: 10, mp: 99 }));
    combat.skill(0, 2000);
    expect(combat.skill(1, 2200)).toBeNull();
    expect(combat.skill(2, 2300)).toBeNull();
    expect(combat.flush(2500)).toBeNull();
    expect(combat.flush(2600)).toEqual(cast(Staff, 2, 20));
    expect(combat.flush(2610)).toBeNull();
  });

  it('기다리던 스킬은 멈추라고 하거나 무기를 바꾸면 나가지 않는다', () => {
    receive(world, 1500, stats({ mp: 99 }));
    combat.skill(0, 2000);
    combat.skill(1, 2300);
    combat.halt();
    expect(combat.flush(2700)).toBeNull();
    combat.skill(0, 9000);
    accept(Staff, 0, 9010);
    combat.skill(1, 9300);
    hear(9400, { type: 'Weapon', id: ME, item: weaponItem(Bow), plus: 0 });
    expect(combat.flush(9900)).toBeNull();
  });

  it('재사용 대기는 서버가 받아들인 때부터 센다', () => {
    combat.skill(0, 2000);
    expect(combat.skill(0, 2050)).toBeNull();
    accept(Staff, 0, 2150);
    expect(combat.skill(0, 5300)).toEqual(refused(Refusal.Cooldown));
    // 서버가 2틱은 기다려 준다.
    expect(combat.skill(0, 5950)).toEqual(cast(Staff, 0, 20));
  });

  it('무기를 바꿨다 돌아와도 재사용 대기는 이어진다', () => {
    accept(Staff, 0, 2000);
    hear(2100, { type: 'Weapon', id: ME, item: weaponItem(Bow), plus: 0 });
    look(Dir.Right);
    expect(combat.skill(0, 2200)).toEqual(cast(Bow, 0, 20));
    hear(3000, { type: 'Weapon', id: ME, item: weaponItem(Staff), plus: 0 });
    expect(combat.skill(0, 3100)).toEqual(refused(Refusal.Cooldown));
  });

  it('답이 사라져도 다시 쓸 수 있고, 거절되면 바로 다시 쓸 수 있다', () => {
    combat.skill(0, 2000);
    expect(combat.skill(0, 3000)).not.toBeNull();
    combat.rejected(RejectCode.OutOfRange, 3100);
    expect(combat.rest).toBeNull();
    expect(combat.skill(0, 3110)).not.toBeNull();
  });

  it('레벨, 전념, 마력, 마을 조건을 미리 보고, 닿는 몬스터가 없으면 허공에 쓴다', () => {
    expect(combat.skill(2, 2000)).toEqual(refused(Refusal.SkillLocked));
    receive(world, 2000, stats({ level: 10, mp: 10 }));
    expect(combat.skill(3, 2000)).toEqual(refused(Refusal.SkillLocked));
    expect(combat.skill(2, 2000)).toEqual(refused(Refusal.NotEnoughMp));
    receive(world, 2100, stats({ level: 10, mp: 60 }), { type: 'Leave', ids: [20] });
    expect(combat.skill(2, 2100)).toEqual(cast(Staff, 2, 0));
    world.me.teleport(TOWN.x, TOWN.y);
    expect(combat.skill(2, 3200)).toEqual(refused(Refusal.NotInTown));
  });

  it('고른 몬스터가 닿지 않는 곳에 있으면 적을 때리는 스킬만 멀다고 한다', () => {
    enterAs(Staff, inkRabbit(20, 6));
    combat.select(monsterOf(world, 20));
    const [fireball] = skillsOf(Staff);
    expect(combat.isFar(fireball!, 2000)).toBe(true);
    receive(world, 2500, moved(20, 5));
    expect(combat.isFar(fireball!, 3000)).toBe(false);
    enterAs(Beads, inkRabbit(20, 3));
    combat.select(monsterOf(world, 20));
    const [touch, combo, chant] = skillsOf(Beads);
    expect([touch, combo, chant].map((skill) => combat.isFar(skill!, 2000))).toEqual([false, true, false]);
  });

  it('다시 접속하면 쉬던 것과 고른 것을 잊는다', () => {
    combat.skill(0, 2000);
    combat.select(monsterOf(world, 20));
    hear(2100, welcome(), stats(), holding(Staff), inkRabbit(20, 4));
    expect([combat.rest, combat.target]).toEqual([null, null]);
    expect(combat.skill(0, 2200)).toEqual(cast(Staff, 0, 20));
  });
});

describe('바라보는 쪽으로 쓰는 스킬', () => {
  /** 대상 없이 허공에 쓴 것. */
  const air = (kind: number, slot = 0) => cast(kind, slot, 0);
  /** 한 칸 떨어진 몬스터가 있는 쪽. */
  const SIDES = [
    ['오른쪽', Dir.Right, 1, 0], ['왼쪽', Dir.Left, -1, 0], ['위', Dir.Up, 0, -1], ['아래', Dir.Down, 0, 1],
  ] as const;
  const enterWith = (kind: number, ...foes: ServerMsg[]) =>
    enterAs(kind, ...foes, stats({ level: 10, mp: 99 }));

  it.each(SIDES)('%s의 몬스터는 그쪽을 볼 때만 맞고, 옆이나 뒤를 보면 허공에 쓴다', (_, ahead, dx, dy) => {
    for (const [, dir] of SIDES) {
      enterWith(Katana, inkRabbit(20, dx, dy));
      look(dir);
      expect(combat.skill(0, 2000)).toEqual(dir === ahead ? cast(Katana, 0, 20) : air(Katana));
      // 서버가 돌리지 않을 대상만 고르므로 보던 쪽을 그대로 본다.
      expect(world.me.dir).toBe(dir);
    }
  });

  it('비스듬히 있으면 서버가 돌아볼 쪽으로 따진다. 가로와 세로가 같으면 가로다', () => {
    const hits = (dx: number, dy: number, dir: number) => {
      enterWith(Glaive, inkRabbit(20, dx, dy));
      look(dir);
      const order = combat.skill(0, 2000);
      return order?.type === 'Skill' && order.target === 20;
    };
    expect([hits(1, 1, Dir.Right), hits(1, 1, Dir.Down)]).toEqual([true, false]);
    expect([hits(2, 1, Dir.Right), hits(2, 1, Dir.Down)]).toEqual([true, false]);
    expect([hits(-1, 2, Dir.Left), hits(-1, 2, Dir.Down)]).toEqual([false, true]);
  });

  it('앞에 여럿이면 고른 것을, 고른 것이 없으면 가장 가까운 것을 때려 그것을 고른다', () => {
    enterWith(Glaive, inkRabbit(20, 2), inkRabbit(21, 1));
    look(Dir.Right);
    expect(combat.skill(0, 2000)).toEqual(cast(Glaive, 0, 21));
    expect(combat.target?.id).toBe(21);
    combat.select(monsterOf(world, 20));
    expect(combat.skill(0, 9000)).toEqual(cast(Glaive, 0, 20));
  });

  it('직접 고른 것이 앞에 없으면 앞의 것을 때리고, 고른 것은 그대로 둔다', () => {
    enterWith(Katana, inkRabbit(20, 1), inkRabbit(21, 0, 1));
    combat.select(monsterOf(world, 20));
    expect(combat.skill(0, 2000)).toEqual(cast(Katana, 0, 21));
    expect(combat.target?.id).toBe(20);
    // 기본 공격은 고른 것을 때리려고 돌아서고, 그 뒤의 스킬은 그쪽으로 나간다.
    expect(combat.attack(2700)).toEqual(attack(20));
    expect(combat.skill(1, 2800)).toEqual(cast(Katana, 1, 20));
  });

  it('저절로 고른 것이 앞에 없으면 앞의 것으로 바꾼다', () => {
    enterWith(Katana, inkRabbit(20, 1), inkRabbit(21, 0, 1));
    combat.attack(2000);
    expect(combat.target?.id).toBe(20);
    look(Dir.Down);
    expect(combat.skill(0, 2700)).toEqual(cast(Katana, 0, 21));
    expect(combat.target?.id).toBe(21);
  });

  it('앞에 있어도 닿지 않거나 돌아가는 몬스터는 맞지 않는다', () => {
    enterWith(Katana, inkRabbit(20, 0, 2), inkRabbit(21, 0, 1));
    monsterOf(world, 21).evadingUntil = 3000;
    expect(combat.skill(0, 2000)).toEqual(air(Katana));
    expect(combat.skill(0, 3000)).toEqual(cast(Katana, 0, 21));
  });

  it('옆에 있어도 앞이 아니면 돌아서지 않고 허공에 쓰며, 그것을 고르지도 않는다', () => {
    enterWith(Katana, inkRabbit(20, 1));
    expect(combat.skill(0, 2000)).toEqual(air(Katana));
    expect([world.me.dir, combat.target]).toEqual([Dir.Down, null]);
    expect(world.self).toMatchObject({ attackAt: 2000, attackDir: Dir.Down });
    // 기본 공격은 대상을 저절로 골라 그쪽으로 돌아서고, 그 뒤의 스킬은 그쪽으로 나간다.
    expect(combat.attack(2700)).toEqual(attack(20));
    expect(combat.skill(1, 2800)).toEqual(cast(Katana, 1, 20));
  });

  it('서버가 걸음을 확인하기 전에는 옛 자리에서도 앞이어야 한다', () => {
    const shot = (confirmed: boolean) => {
      enterWith(Bow, inkRabbit(20, 4, 5));
      world.me.step(Dir.Down, 2000);
      world.me.step(Dir.Down, 2300);
      world.me.step(Dir.Right, 2600);
      if (confirmed) {
        world.me.ack(1, x, y + 1, true, 2910);
        world.me.ack(2, x, y + 2, true, 2920);
        world.me.ack(3, x + 1, y + 2, true, 2930);
      }
      return combat.skill(0, 2940);
    };
    expect(shot(false)).toEqual(air(Bow));
    expect(shot(true)).toEqual(cast(Bow, 0, 20));
  });

  it('활은 멀리 쏘아도 바라보는 쪽으로만 쏜다', () => {
    enterWith(Bow, inkRabbit(20, -6), inkRabbit(21, 5, 2));
    look(Dir.Right);
    expect(combat.skill(0, 2000)).toEqual(cast(Bow, 0, 21));
    enterWith(Bow, inkRabbit(20, -6));
    look(Dir.Right);
    expect(combat.skill(0, 2000)).toEqual(air(Bow));
  });

  it.each([[Staff, 0], [Orb, 1], [Beads, 1]])(
    '%i번 무기는 어느 쪽을 보든 닿는 몬스터를 저절로 골라 돌아선다',
    (kind, slot) => {
      enterWith(kind, inkRabbit(20, -1));
      look(Dir.Right);
      expect(combat.skill(slot, 2000)).toEqual(cast(kind, slot, 20));
      expect(world.me.dir).toBe(Dir.Left);
    },
  );

  it.each([[Glaive], [Katana], [Bow]])('%i번 무기도 기본 공격은 저절로 골라 돌아선다', (kind) => {
    enterWith(kind, inkRabbit(20, -1));
    look(Dir.Right);
    expect(combat.attack(2000)).toEqual(attack(20));
    expect(world.me.dir).toBe(Dir.Left);
  });

  it('나를 노리는 스킬은 앞에 몬스터가 없어도 쓴다', () => {
    enterWith(Glaive, inkRabbit(20, 1));
    expect(combat.skill(2, 2000)).toEqual(cast(Glaive, 2, 0));
  });

  it('몬스터를 골라 두었는데 앞에 닿는 것이 없으면 적을 때리는 스킬만 허공에 나간다고 알린다', () => {
    enterWith(Katana, inkRabbit(20, 1), inkRabbit(21, 0, 3));
    const [draw, , step, read] = skillsOf(Katana);
    const far = (now: number) => [draw, step, read].map((skill) => combat.isFar(skill!, now));
    // 고른 것이 없으면 흐리게 하지 않는다.
    expect(far(2000)).toEqual([false, false, false]);
    combat.select(monsterOf(world, 20));
    // 아래로는 네 칸까지 닿는 그림자 걸음만 맞는다.
    expect(far(2000)).toEqual([true, false, false]);
    look(Dir.Up);
    expect(far(2000)).toEqual([true, true, false]);
    look(Dir.Right);
    expect(far(2000)).toEqual([false, false, false]);
  });
});

describe('치유할 사람', () => {
  const TOUCH = 0;
  beforeEach(() => {
    enterAs(Beads, inkRabbit(20, 1), visitor(8, -4), visitor(9, -7));
    receive(world, 1500, stats({ mp: 99 }));
  });

  it('고르지 않았으면 서버에 맡기고, 때릴 몬스터를 골라 둔 채로도 쓸 수 있다', () => {
    combat.select(monsterOf(world, 20));
    expect(combat.skill(TOUCH, 2000)).toEqual(cast(Beads, TOUCH, 0));
    expect(combat.target?.id).toBe(20);
  });

  it('사람을 고르면 그 사람을 치유하고, 때릴 몬스터는 그대로 둔다', () => {
    combat.select(monsterOf(world, 20));
    combat.select(world.find(8)!);
    expect(combat.skill(TOUCH, 2000)).toEqual(cast(Beads, TOUCH, 8));
    expect(combat.attack(2700)).toEqual(attack(20));
  });

  it('고른 사람이 멀면 알리고, 0.6초 안에 닿으면 한 번 나간다', () => {
    const comes = (at: number) =>
      receive(world, at, { type: 'Moves', moves: [{ id: 9, x: x - 5, y, dir: Dir.Right }] });
    combat.select(world.find(9)!);
    expect(combat.skill(TOUCH, 2000)).toEqual(refused(Refusal.AllyFar));
    expect(combat.flush(2100)).toBeNull();
    comes(2500);
    expect(combat.flush(2500)).toEqual(cast(Beads, TOUCH, 9));
    expect(combat.flush(2510)).toBeNull();
  });

  it('0.6초가 지나서 닿거나, 그사이 고른 것을 바꾸면 나가지 않는다', () => {
    const comes = (at: number) =>
      receive(world, at, { type: 'Moves', moves: [{ id: 9, x: x - 5, y, dir: Dir.Right }] });
    combat.select(world.find(9)!);
    combat.skill(TOUCH, 2000);
    combat.flush(2590);
    comes(2700);
    expect(combat.flush(2700)).toBeNull();
    expect(combat.skill(TOUCH, 4000)).toEqual(cast(Beads, TOUCH, 9));
    receive(world, 5000, { type: 'Moves', moves: [{ id: 9, x: x - 7, y, dir: Dir.Left }] });
    combat.skill(TOUCH, 6000);
    combat.select(world.find(8)!);
    comes(6100);
    expect(combat.flush(6100)).toBeNull();
  });

  it('전념을 이어 가다 바꿔 든 무기로는 닿기를 기다리지 않는다', () => {
    hear(1900, stats({ level: 7, mp: 99 }), focus(bandOf(Glaive)));
    combat.select(world.find(9)!);
    expect(combat.skill(TOUCH, 2000)).toEqual(refused(Refusal.AllyFar));
    receive(world, 2300, { type: 'Moves', moves: [{ id: 9, x: x - 5, y, dir: Dir.Right }] });
    expect(combat.flush(2300)).toBeNull();
  });

  it('너무 멀면 알리고, 쓰러졌으면 다친 사람을 서버가 고르게 한다', () => {
    combat.select(world.find(9)!);
    expect(combat.skill(TOUCH, 2000)).toEqual(refused(Refusal.AllyFar));
    receive(world, 2100, { type: 'Death', id: 9 });
    expect(combat.skill(TOUCH, 2100)).toEqual(cast(Beads, TOUCH, 0));
  });

  it('마을에서도 치유할 수 있다', () => {
    world.me.teleport(TOWN.x, TOWN.y);
    expect(combat.skill(TOUCH, 2000)).toEqual(cast(Beads, TOUCH, 0));
  });

  it('나간 사람은 놓는다', () => {
    combat.select(world.find(8)!);
    receive(world, 2000, { type: 'Leave', ids: [8] });
    expect(combat.ally).toBeNull();
  });
});

describe('무기 교체와 물약', () => {
  it('예비 무기가 있어야 바꾸고, 바꾼 뒤에는 잠시 기다린다', () => {
    enterAs(Katana);
    expect(combat.swap(Slot.Spare, 2000)).toEqual(refused(Refusal.NoSpare));
    receive(world, 2000, holding(Katana, spare(Bow)));
    expect(combat.swap(Slot.Spare, 2000)).toEqual({ type: 'Swap', slot: Slot.Spare });
    // 답을 기다리는 동안 두 번 누른 것은 보내지 않는다.
    expect(combat.swap(Slot.Spare, 2050)).toBeNull();
    hear(2100, { type: 'Cooldown', skill: CooldownKey.Swap, ms: 1500 });
    expect(combat.swap(Slot.Spare, 3000)).toEqual(refused(Refusal.Cooldown));
    expect(combat.swap(Slot.Spare, 3600)).toEqual({ type: 'Swap', slot: Slot.Spare });
  });

  it('물약은 있고, 덜 찼고, 기다림이 끝났을 때만 마신다', () => {
    enterAs(Katana);
    expect(combat.drink(0, 2000)).toEqual(refused(Refusal.NoPotion));
    receive(world, 2000, stats({ hp_potion: 2, mp_potion: 1, mp: 5 }));
    expect(combat.drink(0, 2000)).toEqual(refused(Refusal.AlreadyFull));
    expect(combat.drink(1, 2000)).toEqual({ type: 'UsePotion', kind: 1 });
    const cooldown = { type: 'Cooldown', skill: CooldownKey.MpPotion, ms: 8000 } as const;
    hear(2100, cooldown, stats({ hp: 9, hp_potion: 2, mp_potion: 1, mp: 5 }));
    expect(combat.drink(1, 3000)).toEqual(refused(Refusal.Cooldown));
    // 체력 물약은 따로 센다.
    expect(combat.drink(0, 3000)).toEqual({ type: 'UsePotion', kind: 0 });
  });

  it('물약이 거절돼도 공격은 멈추지 않는다', () => {
    enterAs(Katana, inkRabbit(20, 1), stats({ hp: 9, hp_potion: 1 }));
    combat.drink(0, 2000);
    expect(combat.rejected(RejectCode.Cooldown, 2050)).toBe(true);
    expect(combat.attack(2060)).toEqual(attack(20));
  });
});

describe('이동 스킬', () => {
  /** Z를 누르는 열째 칸. */
  const MOVE = 9;
  beforeEach(() => enterAs(Katana));

  it('대상 없이 나가고, 때리는 자세를 하지 않으며 보던 쪽을 그대로 본다', () => {
    look(Dir.Left);
    expect(combat.skill(MOVE, 2000)).toEqual(cast(Katana, MOVE, 0));
    expect(world.me.dir).toBe(Dir.Left);
    expect(world.self!.attackAt).not.toBe(2000);
    expect(combat.rest).toEqual({ start: 2000, ms: 700 });
  });

  it('처음부터 열려 있고 마을 안에서도 쓴다', () => {
    world.me.teleport(TOWN.x, TOWN.y);
    for (const kind of [Glaive, Katana, Staff, Bow, Orb, Beads]) {
      enterAs(kind);
      world.me.teleport(TOWN.x, TOWN.y);
      expect(combat.skill(MOVE, 2000)).toEqual(cast(kind, MOVE, 0));
    }
  });

  it('마력이 모자라거나 재사용을 기다리는 중이면 다른 스킬처럼 막는다', () => {
    receive(world, 1500, stats({ mp: 5 }));
    expect(combat.skill(MOVE, 2000)).toEqual(refused(Refusal.NotEnoughMp));
    receive(world, 2100, stats({ mp: 99 }));
    expect(combat.skill(MOVE, 2100)).toEqual(cast(Katana, MOVE, 0));
    accept(Katana, MOVE, 2200);
    expect(combat.skill(MOVE, 4000)).toEqual(refused(Refusal.Cooldown));
  });

  it('바로 앞이 막혀 있으면 보내지 않고, 한 칸이라도 갈 수 있으면 보낸다', () => {
    look(Dir.Right);
    wall(world, x + 1, y);
    expect(combat.isBlocked(skillsOf(Katana)[MOVE]!)).toBe(true);
    expect(combat.skill(MOVE, 2000)).toEqual(refused(Refusal.Blocked));
    expect(combat.rest).toBeNull();
    look(Dir.Up);
    wall(world, x, y - 2);
    expect(combat.isBlocked(skillsOf(Katana)[MOVE]!)).toBe(false);
    expect(combat.skill(MOVE, 2100)).toEqual(cast(Katana, MOVE, 0));
  });

  it('활은 뒤로 가므로 등 뒤가 막혔을 때 막힌다', () => {
    enterAs(Bow);
    look(Dir.Right);
    wall(world, x + 1, y);
    expect(combat.skill(MOVE, 2000)).toEqual(cast(Bow, MOVE, 0));
    enterAs(Bow);
    look(Dir.Right);
    wall(world, x - 1, y);
    expect(combat.skill(MOVE, 2000)).toEqual(refused(Refusal.Blocked));
  });

  it('때리는 스킬은 막혔다고 하지 않는다', () => {
    look(Dir.Right);
    wall(world, x + 1, y);
    expect(skillsOf(Katana).filter((skill) => combat.isBlocked(skill)).map(({ id }) => id)).toEqual([83]);
  });

  it('서버가 닿지 않는다고 거절하면 길이 막혔다는 뜻이다', () => {
    combat.skill(MOVE, 2000);
    expect(combat.reasonOf(RejectCode.OutOfRange)).toBe(Refusal.Blocked);
    expect(combat.reasonOf(RejectCode.Cooldown)).toBe(RejectCode.Cooldown);
    expect(combat.rejected(RejectCode.OutOfRange, 2100)).toBe(true);
    enterAs(Staff, inkRabbit(20, 4));
    combat.skill(0, 2000);
    expect(combat.reasonOf(RejectCode.OutOfRange)).toBe(RejectCode.OutOfRange);
  });
});

describe('다음 대상', () => {
  const next = () => {
    combat.selectNext(() => true);
    return combat.target?.id;
  };

  it('가까운 것부터 차례로 고르고, 다 돌면 처음으로 간다', () => {
    enterAs(Katana, inkRabbit(23, 6), inkRabbit(21, 2), inkRabbit(22, 0, 2), inkRabbit(20, 9));
    expect([next(), next(), next(), next(), next()]).toEqual([21, 22, 23, 20, 21]);
  });

  it('화면 밖의 것은 고르지 않고, 없으면 그대로 비운다', () => {
    enterAs(Katana, inkRabbit(20, 1), inkRabbit(21, 9));
    combat.selectNext(({ motion }) => motion.x > x + 5);
    expect(combat.target?.id).toBe(21);
    combat.selectNext(() => false);
    expect(combat.target).toBeNull();
  });
});
