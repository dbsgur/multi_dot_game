import { describe, expect, it } from 'vitest';
import { BossState, Dir, HitKind, PlayerFlag, type ServerMsg, StatusKind } from '../net/protocol';
import { BOSS, MONSTERS, SKILLS } from './data';
import { FX } from './fx';
import {
  FIELD, ME, TOWN, Weapon, inkRabbit, monsterOf, receive, stats, visitor, weaponItem, welcome, worldWith,
} from './testing';
import type { World } from './world';

const { Katana, Staff, Beads, Orb, Bow } = Weapon;
const { x, y } = FIELD;
const BOSS_ID = 50;

const hit = (src: number, dst: number, hp_pct: number, kind: number = HitKind.Normal): ServerMsg => ({
  type: 'Hit', src, dst, amount: 8, kind, hp_pct,
});
const skillId = (key: string) => [...SKILLS.values()].find((skill) => skill.key === key)!.id;
const cast = (src: number, key: string, dx = 0): ServerMsg => ({
  type: 'SkillFx', src, skill: skillId(key), x: x + dx, y,
});
const status = (id: number, kind: number, ms = 4000, src = ME, value = 20): ServerMsg => ({
  type: 'Status', id, status: kind, value, ms, src,
});
const boss = (dx: number): ServerMsg => ({
  type: 'EnterMonster', id: BOSS_ID, kind: BOSS.id, x: x + dx, y, dir: Dir.Left, hp_pct: 100,
});
const texts = ({ effects }: World) => effects.texts.map(({ text, tone }) => [text, tone]);
const kinds = ({ effects }: World) => effects.list.map(({ kind }) => kind);

describe('싸움을 화면 상태로 옮기기', () => {
  it('때린 쪽은 상대를 보고 맞은 쪽은 체력이 준다', () => {
    const world = worldWith(Katana, visitor(8), inkRabbit(20, 1));
    receive(world, 2000, hit(8, 20, 60));
    expect(monsterOf(world, 20)).toMatchObject({ hpPct: 60, hurtAt: 2000 });
    expect(world.entities.get(8)).toMatchObject({ attackAt: 2000, attackDir: Dir.Right });
    // 남이 준 피해까지 숫자로 띄우면 내 것을 찾을 수 없다.
    expect(texts(world)).toEqual([]);
  });

  it('남의 싸움은 옅게, 나와 얽힌 싸움은 또렷하게 그린다', () => {
    const world = worldWith(Katana, visitor(8), inkRabbit(20, 1));
    let now = 2000;
    const isFaint = (blow: ServerMsg) => {
      receive(world, (now += 1000), blow);
      return world.effects.list.map(({ faint }) => faint);
    };
    expect(new Set(isFaint(hit(8, 20, 60)))).toEqual(new Set([true]));
    expect(new Set(isFaint(hit(ME, 20, 50)))).toEqual(new Set([false]));
    expect(new Set(isFaint(hit(20, ME, 90)))).toEqual(new Set([false]));
  });

  it('내가 준 피해, 스킬, 받은 피해, 막은 피해, 이어지는 피해를 다른 모양으로 띄운다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1));
    receive(
      world, 2000, hit(ME, 20, 60), hit(ME, 20, 30, HitKind.Skill), hit(20, ME, 90),
      hit(20, ME, 90, HitKind.Blocked), hit(ME, 20, 29, HitKind.OverTime),
    );
    expect(texts(world)).toEqual([
      ['8', 'dealt'], ['8!', 'strong'], ['-8', 'taken'], ['막음 8', 'blocked'], ['8', 'ticked'],
    ]);
  });

  it('한쪽만 아는 번호면 아는 쪽만 고치고, 모르는 번호는 무시한다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1));
    receive(
      world, 2000, hit(999, 20, 40), hit(20, 998, 40), hit(999, 998, 1),
      { type: 'Death', id: 999 }, { type: 'LevelUp', id: 999, level: 2 },
      status(999, StatusKind.freeze), { type: 'Weapon', id: 999, item: 1, plus: 0 },
      cast(999, 'beads_circle'), { type: 'SkillFx', src: ME, skill: 99, x, y },
    );
    expect(monsterOf(world, 20).hpPct).toBe(40);
    expect(kinds(world)).toEqual([]);
  });

  it('지팡이의 공격은 불덩이가 닿을 때 맞은 것으로 보인다', () => {
    const world = worldWith(Staff, inkRabbit(20, 4));
    receive(world, 2000, hit(ME, 20, 0), { type: 'Death', id: 20 });
    const [bolt, blow] = world.effects.list;
    expect(bolt).toMatchObject({ kind: 'bolt_fire', start: 2000, x, dx: 4 });
    expect(blow).toMatchObject({ kind: 'hit', start: bolt!.end });
    expect(world.effects.texts[0]!.start).toBe(bolt!.end);
    expect(world.fallen).toMatchObject([{ at: bolt!.end }]);
  });

  it('여러 번 때리는 스킬은 숫자도 하나씩 늦게 뜬다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1));
    const blow = hit(ME, 20, 50, HitKind.Skill);
    receive(world, 2000, cast(ME, 'katana_flurry', 1), blow, blow, blow);
    const starts = world.effects.texts.map(({ start }) => start);
    expect(starts).toEqual([2000, 2070, 2140]);
  });

  it('여러 번 때리는 스킬은 첫 타에 쓰러뜨려도 타수만큼 숫자가 뜬다', () => {
    const world = worldWith(Bow, inkRabbit(20, 4));
    const blow = hit(ME, 20, 0, HitKind.Skill);
    const blows = Array.from({ length: 8 }, () => blow);
    receive(world, 2000, cast(ME, 'bow_barrage', 4), ...blows, { type: 'Death', id: 20 });
    expect(texts(world)).toEqual(blows.map(() => ['8!', 'strong']));
    const starts = world.effects.texts.map(({ start }) => start);
    expect(starts.map((start) => start - starts[0]!)).toEqual([0, 70, 140, 210, 280, 350, 420, 490]);
    // 옆으로 비켜 떠서 겹치지 않는다.
    expect(new Set(world.effects.texts.slice(0, 3).map(({ lane }) => lane)).size).toBe(3);
    expect(monsterOf(world, 20)).toBeUndefined();
    expect(world.fallen).toHaveLength(1);
  });

  it('허공에 쓴 스킬은 맞은 것이 없어도 가리킨 칸으로 그린다', () => {
    const world = worldWith(Bow);
    world.me.dir = Dir.Right;
    receive(world, 2000, cast(ME, 'bow_aimed', 7));
    expect(world.effects.list).toMatchObject([{ kind: 'arrow', start: 2000, x, dx: 7, dy: 0 }]);
    expect(texts(world)).toEqual([]);
    // 남이 허공에 쓴 것도 그 사람이 그쪽으로 쏘는 것으로 보인다.
    const fireball: ServerMsg = { type: 'SkillFx', src: 8, skill: skillId('staff_fireball'), x: x - 6, y };
    receive(world, 3000, visitor(8, -1, Staff), fireball);
    expect(world.entities.get(8)).toMatchObject({ attackAt: 3000, attackDir: Dir.Left });
    const [bolt, fire] = world.effects.list.slice(-2);
    expect(bolt).toMatchObject({ kind: 'bolt_fire', x: x - 1, dx: -5, faint: true });
    expect(fire).toMatchObject({ kind: 'fire', x: x - 6, start: bolt!.end });
  });

  it('죽은 몬스터는 Leave 없이 사라지고, 같은 번호로 새 몬스터가 온다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1));
    const first = monsterOf(world, 20);
    receive(world, 2000, hit(ME, 20, 0), { type: 'Death', id: 20 }, inkRabbit(20, 3));
    expect(first.dead).toBe(true);
    expect(world.fallen.map(({ monster }) => monster)).toEqual([first]);
    expect(monsterOf(world, 20)).toMatchObject({ dead: false, hpPct: 100 });
    expect(monsterOf(world, 20)).not.toBe(first);
  });

  it('돌진하면 순간이동하지 않고 미끄러져 간다', () => {
    const world = worldWith(Katana, inkRabbit(20, 4));
    receive(
      world, 2000, cast(ME, 'katana_step', 4), hit(ME, 20, 50, HitKind.Skill),
      { type: 'Teleport', id: ME, x: x + 3, y },
    );
    const halfway = world.me.pose(2060).x;
    expect(halfway).toBeGreaterThan(x);
    expect(halfway).toBeLessThan(x + 3);
    expect(world.me.pose(2200).x).toBe(x + 3);
    expect(kinds(world)).toContain('dash');
  });

  it('대상 없이 돌진해도 갈 수 있는 데까지 미끄러져 가고, 보던 쪽을 그대로 본다', () => {
    const world = worldWith(Katana);
    world.me.dir = Dir.Up;
    // 네 칸 앞을 가리켰지만 두 칸 앞에서 막혔다.
    const leap: ServerMsg = { type: 'SkillFx', src: ME, skill: skillId('katana_step'), x, y: y - 4 };
    receive(world, 2000, leap, { type: 'Teleport', id: ME, x, y: y - 2 });
    const halfway = world.me.pose(2060).y;
    expect(halfway).toBeLessThan(y);
    expect(halfway).toBeGreaterThan(y - 2);
    expect(world.me.pose(2200)).toMatchObject({ x, y: y - 2, dir: Dir.Up });
    expect(kinds(world)).toContain('dash');
    // 한 칸도 못 가면 제자리에서 쓴다.
    receive(world, 5000, { ...leap, y: y - 6 });
    expect(world.me.pose(5200)).toMatchObject({ x, y: y - 2, dir: Dir.Up });
  });

  it('이동 스킬도 미끄러져 가고, 보던 쪽을 그대로 본다', () => {
    const world = worldWith(Katana);
    world.me.dir = Dir.Up;
    receive(world, 2000, cast(ME, 'katana_glide'), { type: 'Teleport', id: ME, x, y: y - 5 });
    const halfway = world.me.pose(2060).y;
    expect(halfway).toBeLessThan(y);
    expect(halfway).toBeGreaterThan(y - 5);
    expect(world.me.pose(2200)).toMatchObject({ x, y: y - 5, dir: Dir.Up });
    expect(kinds(world)).toEqual(['dash']);
  });

  it('뒤로 물러서도 돌아서지 않는다', () => {
    const world = worldWith(Bow);
    world.me.dir = Dir.Right;
    receive(world, 2000, cast(ME, 'bow_backstep'), { type: 'Teleport', id: ME, x: x - 4, y });
    expect(world.me.pose(2200)).toMatchObject({ x: x - 4, y, dir: Dir.Right });
  });

  it('남이 이동 스킬을 써도 미끄러져 가고 때리는 자세는 하지 않는다', () => {
    const world = worldWith(Katana, visitor(8, -1, Staff));
    const blink: ServerMsg = { type: 'SkillFx', src: 8, skill: skillId('staff_blink'), x: x - 1, y };
    receive(world, 2000, blink, { type: 'Teleport', id: 8, x: x - 1, y: y + 6 });
    const guest = world.entities.get(8)!;
    expect(guest.attackAt).not.toBe(2000);
    const halfway = world.poseOf(guest, 2060).y;
    expect(halfway).toBeGreaterThan(y);
    expect(halfway).toBeLessThan(y + 6);
    expect(world.poseOf(guest, 2300)).toMatchObject({ x: x - 1, y: y + 6, dir: Dir.Down });
    expect(world.effects.list.map(({ kind, faint }) => [kind, faint])).toEqual([['dash', true]]);
  });

  it('비스듬히 뛰어들면 서버처럼 선 자리에서 대상을 본다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1, 3));
    const leap: ServerMsg = { type: 'SkillFx', src: ME, skill: skillId('katana_step'), x: x + 1, y: y + 3 };
    receive(world, 2000, leap, { type: 'Teleport', id: ME, x, y: y + 2 });
    expect(world.me.dir).toBe(Dir.Right);
  });

  it('무기를 바꾸거나 강화하면 겉모습이 바로 바뀐다', () => {
    const world = worldWith(Katana, visitor(8));
    receive(
      world, 2000, { type: 'Weapon', id: 8, item: weaponItem(Orb), plus: 120 },
      { type: 'Weapon', id: ME, item: weaponItem(Staff), plus: 7 },
    );
    expect(world.entities.get(8)).toMatchObject({ weapon: weaponItem(Orb), weaponPlus: 120 });
    expect(world.self).toMatchObject({ weapon: weaponItem(Staff), weaponPlus: 7 });
  });

  it('끝난 이펙트를 치우고 아무리 몰려도 쌓이지 않는다', () => {
    const world = worldWith(Katana, visitor(8), inkRabbit(20, 1));
    for (let i = 0; i < 1000; i++) receive(world, 2000, hit(8, 20, 60), hit(ME, 20, 60));
    expect(world.effects.list.length).toBeLessThanOrEqual(240);
    expect(world.effects.texts.length).toBeLessThanOrEqual(40);
    receive(world, 9000, { type: 'Pong', t: 0 });
    expect([world.effects.list, world.effects.texts]).toEqual([[], []]);
  });
});

describe('치유와 도움', () => {
  it('저절로 회복한 것은 막대만 채운다', () => {
    const world = worldWith(Beads, visitor(8));
    receive(world, 2000, hit(8, 8, 50, HitKind.Heal), hit(ME, ME, 60, HitKind.Heal));
    expect(world.entities.get(8)!.hpPct).toBe(50);
    expect([texts(world), kinds(world)]).toEqual([[], []]);
  });

  it('내가 치유하면 나와 남에게 숫자와 그림이 뜬다', () => {
    const world = worldWith(Beads, visitor(8));
    receive(
      world, 3000, cast(ME, 'beads_circle'), hit(ME, ME, 85, HitKind.Heal), hit(ME, 8, 75, HitKind.Heal),
    );
    expect(texts(world)).toEqual([['+8', 'healed'], ['+8', 'healed']]);
    expect(world.effects.list.map(({ kind, owner }) => [kind, owner?.id])).toEqual([
      ['heal', ME], ['heal', 8],
    ]);
  });

  it('남이 나를 치유하면 이름을 1.5초 띄우고, 모르는 사람이면 숫자만 띄운다', () => {
    const world = worldWith(Katana, visitor(8));
    receive(world, 2000, hit(8, ME, 85, HitKind.Heal), hit(999, ME, 90, HitKind.Heal));
    expect(world.effects.texts).toMatchObject([
      { text: '+8', by: '손님8', start: 2000, end: 3500 }, { text: '+8', by: null },
    ]);
  });

  it('도운 몫이 든 보상에는 "도움"이 붙고, 빈 보상은 띄우지 않는다', () => {
    const world = worldWith(Beads);
    receive(world, 2000, { type: 'Reward', exp: 11, gold: 3, help: true });
    receive(world, 2100, { type: 'Reward', exp: 0, gold: 0, help: false });
    expect(texts(world)).toEqual([['+11 경험치 +3 골드 도움', 'gained']]);
  });
});

describe('상태 효과', () => {
  it('알려 준 시간만큼 이어지고, 0이면 바로 풀린다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1));
    receive(world, 2000, status(20, StatusKind.stun, 2000), status(ME, StatusKind.reduce, 10_000));
    const { statuses } = monsterOf(world, 20);
    expect([statuses.has('stun', 3999), statuses.has('stun', 4000)]).toEqual([true, false]);
    receive(world, 5000, status(ME, StatusKind.reduce, 0));
    expect(world.self!.statuses.active(5000)).toEqual([]);
  });

  it('남이 걸어 준 효과에는 이름이 남고, 내가 걸었거나 모르는 사람이면 남지 않는다', () => {
    const world = worldWith(Katana, visitor(8));
    const by = (src: number) => {
      receive(world, 2000, status(ME, StatusKind.atk_up, 4000, src));
      return world.self!.statuses.active(2000)[0]!.by;
    };
    expect([by(8), by(ME), by(0), by(999)]).toEqual(['손님8', null, null, null]);
  });

  it('느려진 몬스터는 그만큼 천천히 걸어 보인다', () => {
    const world = worldWith(Katana, inkRabbit(20, 3));
    receive(world, 2000, status(20, StatusKind.slow, 9000, ME, 50));
    const moves = [{ id: 20, x: x + 2, y, dir: Dir.Left }];
    receive(world, 2100, { type: 'Moves', moves });
    const { motion, moveTicks } = monsterOf(world, 20);
    const arrives = (ms: number) => motion.sample(2100 + 500 + ms).x === x + 2;
    expect(arrives(moveTicks * 100)).toBe(false);
    expect(arrives(moveTicks * 200)).toBe(true);
  });

  it('쓰러지면 걸린 효과가 모두 사라진다', () => {
    const world = worldWith(Katana);
    receive(world, 2000, status(ME, StatusKind.atk_up, 9000), { type: 'Death', id: ME });
    expect(world.self!.statuses.active(2000)).toEqual([]);
  });
});

describe('보스', () => {
  const alive = (hp: number): ServerMsg => ({
    type: 'Boss', state: BossState.Alive, next_in: 452, id: BOSS_ID, x: 230, y: 238, hp, max_hp: 10_000,
  });
  const waiting: ServerMsg = {
    type: 'Boss', state: BossState.Waiting, next_in: 90, id: 0, x: 0, y: 0, hp: 0, max_hp: 0,
  };
  const slam = (radius: number, ms = 1500): ServerMsg => ({ type: 'Slam', x, y, radius, ms });

  it('없는 동안은 제단 자리와 다음에 나타날 때를, 있는 동안은 자리와 체력과 떠날 때를 안다', () => {
    const world = worldWith(Katana);
    receive(world, 2000, waiting);
    expect(world.boss).toMatchObject({ id: 0, x: BOSS.x, y: BOSS.y, changesAt: 92_000 });
    receive(world, 92_000, alive(9000));
    expect(world.boss).toMatchObject({
      id: BOSS_ID, x: 230, y: 238, hp: 9000, maxHp: 10_000, changesAt: 544_000,
    });
  });

  it('사라지면 점수도 처음으로 돌아간다', () => {
    const world = worldWith(Katana);
    receive(world, 2000, alive(9000), { type: 'BossPoints', points: 3, need: 6 });
    expect(world.bossPoints).toEqual({ points: 3, need: 6 });
    receive(world, 3000, waiting);
    expect(world.bossPoints).toBeNull();
  });

  it('두 칸보다 먼 사람을 때릴 때만 날아가는 그림을 그린다', () => {
    const near = worldWith(Katana, boss(2));
    receive(near, 2000, hit(BOSS_ID, ME, 50));
    expect(kinds(near)).toEqual(['hit']);
    const far = worldWith(Katana, boss(3));
    receive(far, 2000, hit(BOSS_ID, ME, 50));
    expect(kinds(far)).toEqual(['bolt_fire', 'hit']);
    expect(far.self!.hurtAt).toBeGreaterThan(2000);
  });

  it('내가 때렸을 때만 번쩍이고, 남이 때리면 체력만 준다', () => {
    const world = worldWith(Katana, visitor(8), boss(1));
    receive(world, 2000, hit(8, BOSS_ID, 90), hit(8, BOSS_ID, 80, HitKind.Skill));
    expect(monsterOf(world, BOSS_ID)).toMatchObject({ hpPct: 80, hurtAt: -Infinity });
    receive(world, 3000, hit(ME, BOSS_ID, 70));
    expect(monsterOf(world, BOSS_ID)).toMatchObject({ hpPct: 70, hurtAt: 3000 });
  });

  it('보이지 않는 사람이 때린 것과 틱마다 오는 체력은 막대만 바꾼다', () => {
    const world = worldWith(Katana, boss(1));
    const summary = (hp_pct: number): ServerMsg => ({
      type: 'Hit', src: BOSS_ID, dst: BOSS_ID, amount: 0, kind: HitKind.Heal, hp_pct,
    });
    const hpAfter = (blow: ServerMsg) => {
      receive(world, 2000, blow);
      return monsterOf(world, BOSS_ID).hpPct;
    };
    expect(hpAfter(summary(64))).toBe(64);
    expect(hpAfter(hit(999, BOSS_ID, 63, HitKind.Skill))).toBe(63);
    expect(hpAfter(hit(999, BOSS_ID, 62))).toBe(62);
    expect([texts(world), kinds(world)]).toEqual([[], []]);
    expect(monsterOf(world, BOSS_ID).hurtAt).toBe(-Infinity);
  });

  it('내려칠 자리는 예고한 시간이 지나면 터지고, 그 전에 쓰러지면 아무 일도 없다', () => {
    const world = worldWith(Katana, boss(2));
    receive(world, 2000, slam(3), slam(2));
    expect(world.slams).toMatchObject([{ radius: 3, end: 3500 }, { radius: 2, end: 3500 }]);
    expect(world.effects.list).toMatchObject([
      { kind: 'slam', start: 3500 }, { kind: 'quake', start: 3500 },
    ]);
    receive(world, 2500, { type: 'Death', id: BOSS_ID });
    expect([world.slams, world.effects.list]).toEqual([[], []]);
    receive(world, 3000, slam(3));
    receive(world, 3500, waiting);
    expect([world.slams, world.effects.list]).toEqual([[], []]);
  });

  it('내려치기에 맞은 사람에게는 날아가는 그림을 그리지 않는다', () => {
    const world = worldWith(Katana, boss(3));
    receive(world, 2000, slam(3));
    receive(world, 3450, hit(BOSS_ID, ME, 300));
    expect(kinds(world)).toEqual(['slam', 'hit']);
    receive(world, 5000, hit(BOSS_ID, ME, 50));
    expect(kinds(world)).toContain('bolt_fire');
  });
});

describe('바깥 땅의 몬스터', () => {
  const foe = (key: string, dx: number): ServerMsg => {
    const { id: kind } = [...MONSTERS.values()].find((monster) => monster.key === key)!;
    return { type: 'EnterMonster', id: 20, kind, x: x + dx, y, dir: Dir.Left, hp_pct: 100 };
  };
  const shown = (key: string, dx: number) => {
    const world = worldWith(Katana, foe(key, dx));
    receive(world, 2000, hit(20, ME, 50));
    return kinds(world);
  };

  it('멀리서 때리는 것은 저마다의 그림이 날아오고, 붙으면 날아오지 않는다', () => {
    expect(shown('three_legged_crow', 3)).toEqual(['bolt_fire', 'hit']);
    expect(shown('manticore', 5)).toEqual(['arrow', 'hit']);
    expect(shown('three_legged_crow', 2)).toEqual(['hit']);
    expect(shown('cloud_maiden', 3)).toEqual(['hit']);
  });

  it('날아가는 그림은 모두 있는 것이다', () => {
    for (const { key, shot } of MONSTERS.values()) if (shot) expect(FX, key).toHaveProperty(shot);
  });
});

describe('죽음과 부활', () => {
  const death: ServerMsg = { type: 'Death', id: ME };
  const back: ServerMsg = { type: 'Teleport', id: ME, ...TOWN };

  it('쓰러지면 잃은 경험치를 알고, 순간이동하면 깨어난다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1));
    receive(world, 2000, stats({ level: 3, exp: 100, hp: 5 }));
    receive(world, 3000, hit(20, ME, 0), death, stats({ level: 3, exp: 95, hp: 0 }));
    expect(world.self).toMatchObject({ dead: true, hpPct: 0 });
    expect(world.death).toEqual({ at: 3000, lostExp: 5 });
    receive(world, 6000, back, stats({ level: 3, exp: 95 }));
    expect(world.self).toMatchObject({ dead: false, hpPct: 100 });
    expect(world.death).toBeNull();
    expect(world.me.pose(6000)).toMatchObject(TOWN);
  });

  it('쓰러진 틱에 얻은 경험치는 잃은 양에서 빼지 않는다', () => {
    const world = worldWith(Katana);
    const reward: ServerMsg = { type: 'Reward', exp: 11, gold: 0, help: false };
    receive(world, 2000, stats({ level: 3, exp: 100 }));
    receive(world, 3000, death, reward, stats({ level: 3, exp: 106, hp: 0 }));
    expect(world.death!.lostExp).toBe(5);
  });

  it('남은 쓰러진 자리에 있다가 순간이동하면 깨어난다', () => {
    const world = worldWith(Katana, visitor(8), visitor(9, -2, Katana, PlayerFlag.Dead));
    receive(world, 2000, { type: 'Death', id: 8 });
    expect(world.entities.get(8)).toMatchObject({ dead: true, hpPct: 0 });
    expect(world.entities.get(9)!.dead).toBe(true);
    receive(world, 5000, { type: 'Teleport', id: 8, ...TOWN });
    expect(world.entities.get(8)).toMatchObject({ dead: false, hpPct: 100 });
  });

  it('쓰러진 채 끊겼다 다시 들어오면 깨끗한 상태로 시작한다', () => {
    const world = worldWith(Katana, inkRabbit(20, 1));
    receive(world, 2000, status(ME, StatusKind.burn), hit(20, ME, 0), death, stats({ hp: 0 }));
    receive(world, 9000, welcome(), stats());
    expect(world.self).toMatchObject({ dead: false, hpPct: 100 });
    expect(world.self!.statuses.active(9000)).toEqual([]);
    expect([world.death, world.entities.size, world.effects.texts.length]).toEqual([null, 0, 0]);
    expect([world.inventory, world.cooldowns.size, world.boss, world.slams]).toEqual([[], 0, null, []]);
  });
});
