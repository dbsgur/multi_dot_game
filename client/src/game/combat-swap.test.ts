import { beforeEach, describe, expect, it } from 'vitest';
import { CooldownKey, FocusBand, RejectCode, type ServerMsg, Slot } from '../net/protocol';
import { Combat, Refusal } from './combat';
import { skillsOf } from './data';
import { bandOf } from './focus';
import {
  ME, Weapon, boons, focus, holding, inkRabbit, receive, spare, stats, weaponItem, welcome, worldWith,
} from './testing';
import type { World } from './world';

const { Glaive, Katana, Bow } = Weapon;
const FOE = 20;
/** 접속하면 보고 서는 아래쪽의 바로 앞 칸에 있다. 카타나와 활은 바라보는 쪽으로 스킬을 쓴다. */
const foe = () => inkRabbit(FOE, 0, 1);

const refused = (reason: number) => ({ type: 'Refused', reason });
const cast = (kind: number, slot: number) => ({
  type: 'Skill', skill: skillsOf(kind)[slot]!.id, target: FOE,
});

let world: World;
let combat: Combat;
/** 서버의 말을 세계와 싸움이 함께 듣는다. */
const hear = (now: number, ...msgs: ServerMsg[]) => {
  receive(world, now, ...msgs);
  for (const msg of msgs) combat.apply(msg, now);
};
/** 카타나를 넣고 활을 든 답. */
const armed = (now: number) =>
  hear(now, { type: 'Cooldown', skill: CooldownKey.Swap, ms: 1500 }, {
    type: 'Weapon', id: ME, item: weaponItem(Bow), plus: 0,
  });

beforeEach(() => {
  world = worldWith(Katana, foe(), stats({ level: 10, mp: 99 }), holding(Katana, spare(Bow)));
  combat = new Combat(world);
  combat.swap(Slot.Spare, 2000);
});

describe('무기를 바꾸는 동안 누른 스킬', () => {
  it('새 무기를 들 때까지 보내지 않다가, 새 무기의 같은 칸으로 한 번만 나간다', () => {
    expect(combat.skill(0, 2080)).toBeNull();
    expect(combat.flush(2090)).toBeNull();
    armed(2200);
    expect(combat.flush(2210)).toEqual(cast(Bow, 0));
    expect(combat.flush(2220)).toBeNull();
    expect(combat.flush(2900)).toBeNull();
  });

  it('여럿을 눌렀으면 마지막 것만 나간다', () => {
    combat.skill(0, 2080);
    combat.skill(1, 2120);
    armed(2200);
    expect(combat.flush(2210)).toEqual(cast(Bow, 1));
    expect(combat.flush(2900)).toBeNull();
  });

  it('잠김, 마력, 재사용 대기는 새 무기의 것으로 그때 따진다', () => {
    const pressed = (slot: number, ...before: ServerMsg[]) => {
      world = worldWith(Katana, foe(), stats({ level: 10, mp: 99 }), holding(Katana, spare(Bow)));
      combat = new Combat(world);
      hear(1900, ...before);
      combat.swap(Slot.Spare, 2000);
      expect(combat.skill(slot, 2080)).toBeNull();
      armed(2200);
      return combat.flush(2210);
    };
    const [aim] = skillsOf(Bow);
    expect(pressed(3, focus(FocusBand.None, { [Katana]: 1 }))).toEqual(refused(Refusal.SkillLocked));
    expect(pressed(3, focus(FocusBand.None, { [Bow]: 1 }))).toEqual(cast(Bow, 3));
    expect(pressed(0, stats({ level: 10, mp: 0 }))).toEqual(refused(Refusal.NotEnoughMp));
    expect(pressed(0, { type: 'Cooldown', skill: aim!.id, ms: 4000 })).toEqual(refused(Refusal.Cooldown));
  });

  it('같은 무기끼리 바꾸면 Weapon이 오지 않으므로 바꾸기의 재사용 대기로 안다', () => {
    combat.skill(0, 2080);
    hear(2200, { type: 'Cooldown', skill: CooldownKey.Swap, ms: 1500 });
    expect(combat.flush(2210)).toEqual(cast(Katana, 0));
  });

  it('바꾸기 전부터 기다리던 스킬은 버린다', () => {
    world = worldWith(Katana, foe(), stats({ level: 10, mp: 99 }), holding(Katana, spare(Bow)));
    combat = new Combat(world);
    expect(combat.skill(0, 2000)).toEqual(cast(Katana, 0));
    expect(combat.skill(1, 2200)).toBeNull();
    expect(combat.swap(Slot.Spare, 2300)).toEqual({ type: 'Swap', slot: Slot.Spare });
    expect(combat.flush(2700)).toBeNull();
    armed(2800);
    expect(combat.flush(2810)).toBeNull();
  });

  it('싸우면 전념이 끝나는 무기로 바꿀 때는 기억하지 않고 조용히 버린다', () => {
    hear(5000, focus(bandOf(Katana)));
    combat.swap(Slot.Spare, 5000);
    expect(combat.skill(0, 5080)).toBeNull();
    armed(5200);
    expect(combat.flush(5210)).toBeNull();
    // 새 무기를 든 뒤에 누른 것은 유저가 정한 것이다.
    expect(combat.skill(0, 5300)).toEqual(cast(Bow, 0));
  });

  it('함께 이어 갈 자리가 남았으면 싸움을 멈추지 않고 누른 스킬도 기억한다', () => {
    hear(5000, focus(bandOf(Katana)), boons({ slots: 1 }));
    combat.swap(Slot.Spare, 5000);
    expect(combat.skill(0, 5080)).toBeNull();
    armed(5200);
    expect(combat.flush(5210)).toEqual(cast(Bow, 0));
  });

  it('추가 칸의 무기로 바로 바꾸고, 빈 칸이면 보내지 않는다', () => {
    const extra = { item: weaponItem(Glaive), plus: 0, slot: Slot.Extra };
    hear(5000, boons({ slots: 2 }), holding(Katana, spare(Bow), extra));
    expect(combat.swap(Slot.Extra, 5000)).toEqual({ type: 'Swap', slot: Slot.Extra });
    expect(combat.swap(Slot.Extra + 1, 7000)).toEqual(refused(Refusal.NoSpare));
  });

  it('바꾸기가 거절되면 버리고, 다음 스킬은 들고 있는 무기로 바로 나간다', () => {
    combat.skill(0, 2080);
    combat.rejected(RejectCode.Cooldown, 2200);
    expect(combat.flush(2210)).toBeNull();
    expect(combat.skill(1, 2300)).toEqual(cast(Katana, 1));
  });

  it('그사이 기본 공격이 거절된 것은 바꾸기와 상관없다', () => {
    combat.skill(0, 2080);
    combat.attack(2100);
    combat.rejected(RejectCode.OutOfRange, 2150);
    combat.rejected(RejectCode.Cooldown, 2160);
    expect(combat.skill(0, 2170)).toBeNull();
    armed(2200);
    expect(combat.flush(2210)).toEqual(cast(Bow, 0));
  });

  it('1초 안에 답이 없으면 버리고 다음 스킬은 평소처럼 나간다', () => {
    combat.skill(0, 2080);
    expect(combat.skill(1, 3000)).toEqual(cast(Katana, 1));
    armed(3100);
    expect(combat.flush(3110)).toBeNull();
  });

  it('멈추라고 하거나 다시 접속하면 버린다', () => {
    combat.skill(0, 2080);
    combat.halt();
    armed(2200);
    expect(combat.flush(2210)).toBeNull();

    combat.swap(Slot.Spare, 4000);
    combat.skill(0, 4080);
    hear(4100, welcome(), stats({ mp: 99 }), holding(Katana), foe());
    expect(combat.flush(4110)).toBeNull();
    expect(combat.skill(0, 4120)).toEqual(cast(Katana, 0));
  });
});

describe('오래 기다린 스킬', () => {
  beforeEach(() => {
    world = worldWith(Glaive, foe(), stats({ level: 10, mp: 99 }));
    combat = new Combat(world);
    combat.skill(0, 2000);
    expect(combat.skill(1, 2200)).toBeNull();
  });

  it('탭을 떠났다 돌아온 뒤에는 나가지 않는다', () => {
    expect(combat.flush(62_200)).toBeNull();
    expect(combat.flush(62_210)).toBeNull();
  });

  it('프레임이 조금 밀린 것과, 앞 스킬의 답이 늦어 더 기다린 것은 나간다', () => {
    expect(combat.flush(2880)).toEqual(cast(Glaive, 1));
    combat.skill(0, 9000);
    expect(combat.skill(1, 9050)).toBeNull();
    hear(9400, { type: 'Cooldown', skill: skillsOf(Glaive)[0]!.id, ms: 4000 });
    expect(combat.flush(9800)).toBeNull();
    expect(combat.flush(9910)).toEqual(cast(Glaive, 1));
  });
});
