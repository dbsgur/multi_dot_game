import {
  FOCUS,
  MAX_LEVEL,
  MONSTERS,
  SKILLS,
  SKILL_REST_MS,
  type Skill,
  isMove,
  isUnlocked,
  weaponOf,
} from '../../src/game/data';
import { bandOf, kindsIn } from '../../src/game/focus';
import { DELTA, facing } from '../../src/game/motion';
import { cooldownOf, mostFocused } from '../../src/game/rebirth';
import { strideDir, strideEnd } from '../../src/game/stride';
import { distance, isOnScreenOf } from '../../src/game/targeting';
import { isInTown } from '../../src/game/zones';
import { FocusBand, HitKind, RejectCode, StatusKind } from '../../src/net/protocol';
import {
  type Foe,
  type Member,
  type Room,
  fullOf,
  isBoss,
  needOf,
  percentOf,
  statsOf,
  strengthOf,
  weaponKind,
} from './fake-state';
import { visit } from './fake-travel';
import { map } from './walker';

const TICK_MS = 100;
const REVIVE_TICKS = 30;
/** 진짜 서버는 이만큼 일찍 온 요청을 기다렸다가 처리한다. 여기서는 바로 받아 준다. */
const EARLY_TICKS = 2;
/** 스킬끼리, 스킬과 기본 공격이 함께 쉬는 시간을 담는 칸. 실제 스킬 id와 겹치지 않는다. */
export const REST = 200;
const CONTROL: readonly string[] = ['stun', 'freeze', 'root'];
const OVER_TIME = ['burn', 'bleed', 'poison'] as const;

interface Spot {
  x: number;
  y: number;
}

export function attack(room: Room, member: Member, target: number): void {
  const { range } = weaponOf(weaponKind(member));
  const foe = aim(room, member, target, range);
  if (!foe) return;
  face(member, foe);
  fight(member);
  settle(room, member, [strike(room, member, foe, 1, HitKind.Normal)]);
}

export function cast(room: Room, member: Member, id: number, target: number): void {
  const skill = SKILLS.get(id);
  const kind = weaponKind(member);
  const reject = (code: number) => void member.outbox.push({ type: 'Reject', code });
  if (!skill || skill.weapon !== kind || !isUnlocked(skill, member.level, member.focus.counts[kind - 1]!)) {
    return reject(RejectCode.SkillLocked);
  }
  if (room.tick + EARLY_TICKS < Math.max(readyAt(member, id), readyAt(member, REST))) {
    return reject(RejectCode.Cooldown);
  }
  if (member.mp < skill.mp) return reject(RejectCode.NotEnoughMp);
  if ((skill.power > 0 || skill.target === 'enemy') && isInTown(member.x, member.y)) {
    return reject(RejectCode.NotInTown);
  }
  // 적에게 쓰는 스킬은 대상이 없으면 바라보는 쪽의 허공에 쓴다.
  const air = skill.target === 'enemy' && target === 0;
  // 대상 없이 뛰어들면 대상 옆에 서듯 한 칸 덜 가서, 선 칸의 바로 앞에 쓴다. 못 가면 제자리다.
  const walkable = (x: number, y: number) => map.isWalkable(x, y);
  const leap: Spot | null =
    air && skill.shape === 'dash'
      ? (strideEnd({ shape: 'step', size: skill.range - 1 }, member, member.dir, walkable) ?? member)
      : null;
  const center = leap
    ? ahead(leap, member.dir, 1)
    : air
      ? ahead(member, member.dir, skill.range)
      : skill.target === 'enemy'
        ? aim(room, member, target, skill.range)
        : skill.target === 'ally'
          ? patient(room, member, target, skill.range)
          : member;
  if (!center) return;
  if (skill.shape === 'screen' && reached(room, member, skill, center).length === 0) {
    return reject(RejectCode.OutOfRange);
  }
  // 막혀서 한 칸도 못 가면 마력과 재사용을 쓰지 않는다.
  const landing = isMove(skill) ? strideEnd(skill, member, member.dir, walkable) : null;
  if (isMove(skill) && !landing) return reject(RejectCode.OutOfRange);
  member.mp -= skill.mp;
  const ms = cooldownOf(skill, member.boons.cooldowns[kind - 1]!);
  member.cooldowns.set(id, room.tick + ms / TICK_MS);
  member.cooldowns.set(REST, room.tick + SKILL_REST_MS / TICK_MS);
  face(member, center);
  fight(member);
  member.outbox.push({ type: 'Cooldown', skill: id, ms });
  room.broadcast({ type: 'SkillFx', src: member.id, skill: id, x: center.x, y: center.y });

  if (skill.hp_left) payWithHealth(room, member, skill.hp_left);

  const struck = skill.power > 0 || skill.target === 'enemy' || hasFoeEffect(skill)
    ? reached(room, member, skill, center)
    : [];
  const scale = 1 + FOCUS.power_per_band * member.focus.counts[kind - 1]!;
  const power = Math.floor(attackOf(member) * skill.power * scale + 1e-6);
  for (let hit = 0; hit < skill.hits; hit++) {
    for (const foe of struck) wound(room, member, foe, power, HitKind.Skill);
  }
  if (skill.lasts_ms) {
    member.rain = { power, startedAt: room.tick, endsAt: room.tick + skill.lasts_ms / TICK_MS };
    afflict(room, member, 'rain', 0, skill.lasts_ms, member.id);
  }
  if (leap) {
    // 뛰어든 것이라 지나는 칸을 밟은 것으로 치지 않는다. 제자리면 알릴 것이 없다.
    if (leap.x !== member.x || leap.y !== member.y) {
      member.steps = [];
      Object.assign(member, { x: leap.x, y: leap.y });
      room.broadcast({ type: 'Teleport', id: member.id, x: member.x, y: member.y });
    }
  } else if (skill.shape === 'dash') {
    Object.assign(member, beside(member, center));
    room.broadcast({ type: 'Teleport', id: member.id, x: member.x, y: member.y });
  }
  if (landing) stride(room, member, skill, landing);
  for (const { kind: name, to, value, ms } of skill.effects) {
    if (to === 'allies' || to === 'self' || skill.target === 'ally') {
      const near = [...room.members.values()].filter(
        (other) => other.revivesAt === null && distance(other, member) <= skill.size,
      );
      const people = to === 'allies' ? near : to === 'self' ? [member] : [center as Member];
      for (const person of people) help(room, member, person, name, value, ms);
    } else {
      for (const foe of struck) {
        if (foe.hp > 0 && !(isBoss(foe) && CONTROL.includes(name))) afflict(room, foe, name, value, ms, member.id);
      }
    }
  }
  settle(room, member, struck);
}

/** 최대 체력의 `left`만큼까지 떨어뜨린다. 이미 그보다 적으면 그대로다. */
function payWithHealth(room: Room, member: Member, left: number): void {
  const { id, hp } = member;
  const max = fullOf(member).hp;
  member.hp = Math.min(hp, Math.max(1, Math.floor(max * left)));
  if (member.hp === hp) return;
  const hp_pct = percentOf(member.hp, max);
  room.broadcast({ type: 'Hit', src: id, dst: id, amount: hp - member.hp, kind: HitKind.OverTime, hp_pct });
}

/** 내리는 비가 1초마다 지금 서 있는 자리의 화면 전체를 때린다. 마을에 들어가면 그친다. */
function pour(room: Room, member: Member): void {
  const { rain } = member;
  if (!rain) return;
  if (isInTown(member.x, member.y)) {
    member.rain = null;
    afflict(room, member, 'rain', 0, 0, 0);
    return;
  }
  if (room.tick >= rain.endsAt) {
    member.rain = null;
    return;
  }
  const age = room.tick - rain.startedAt;
  if (age === 0 || age % 10 !== 0) return;
  const foes = [...room.foes.values()].filter((foe) => isOnScreenOf(member, foe));
  for (const foe of foes) wound(room, member, foe, rain.power, HitKind.Skill);
  settle(room, member, foes);
}

/** 효과를 걸고 보는 사람에게 알린다. */
export function afflict(
  room: Room,
  target: Member | Foe,
  name: string,
  value: number,
  ms: number,
  src: number,
): void {
  const status = StatusKind[name as keyof typeof StatusKind];
  if (ms === 0) target.statuses.delete(status);
  else target.statuses.set(status, { value, until: room.tick + ms / TICK_MS, src });
  room.broadcast({ type: 'Status', id: target.id, status, value: Math.round(value * 100), ms, src });
}

/** 몬스터가 사람을 때린다. */
function strikeBack(room: Room, foe: Foe, member: Member): void {
  const { atk } = MONSTERS.get(foe.kind)!;
  const full = fullOf(member);
  const guarded = atk * (1 - strengthOf(foe, 'atk_down')) - full.def * (1 + strengthOf(member, 'def_up'));
  const amount = Math.ceil(Math.max(1, Math.floor(guarded)) * (1 - strengthOf(member, 'reduce')));
  const { id } = member;
  if (member.statuses.has(StatusKind.shield)) {
    const hp_pct = percentOf(member.hp, full.hp);
    room.broadcast({ type: 'Hit', src: foe.id, dst: id, amount, kind: HitKind.Blocked, hp_pct });
    return;
  }
  hurt(room, member, amount, foe.id);
  if (member.hp === 0) foe.anger = null;
}

function hurt(room: Room, member: Member, amount: number, src: number): void {
  member.hp = Math.max(0, member.hp - amount);
  const hp_pct = percentOf(member.hp, fullOf(member).hp);
  room.broadcast({ type: 'Hit', src, dst: member.id, amount, kind: HitKind.Normal, hp_pct });
  if (member.hp === 0) {
    member.revivesAt = room.tick + REVIVE_TICKS;
    member.steps = [];
    member.statuses.clear();
    member.rain = null;
    member.exp -= Math.floor(member.exp / 20);
    room.broadcast({ type: 'Death', id: member.id });
  }
  member.outbox.push(statsOf(member));
}

/** 지속 피해와 회복, 다 된 효과, 반격을 한 틱만큼 진행한다. */
export function advance(room: Room): void {
  const everySecond = room.tick % 10 === 0;
  for (const foe of [...room.foes.values()]) {
    expire(room, foe);
    const caster = [...foe.statuses.values()].map(({ src }) => room.members.get(src)).find(Boolean);
    if (everySecond && caster) {
      for (const name of OVER_TIME) {
        const power = strengthOf(foe, name);
        if (power === 0 || foe.hp === 0) continue;
        const amount = Math.max(1, Math.floor(fullOf(caster).atk * power));
        foe.hp = Math.max(0, foe.hp - amount);
        const hp_pct = percentOf(foe.hp, foe.maxHp);
        room.broadcast({ type: 'Hit', src: caster.id, dst: foe.id, amount, kind: HitKind.OverTime, hp_pct });
      }
      settle(room, caster, [foe]);
    }
    const { anger } = foe;
    const still = foe.statuses.has(StatusKind.stun) || foe.statuses.has(StatusKind.freeze);
    if (!anger || still || (room.tick + foe.id) % MONSTERS.get(foe.kind)!.attack_ticks !== 0) continue;
    if (distance(foe, anger) <= MONSTERS.get(foe.kind)!.attack_range) strikeBack(room, foe, anger);
  }
  for (const member of room.members.values()) {
    expire(room, member);
    pour(room, member);
    const regen = strengthOf(member, 'regen');
    if (everySecond && regen > 0) heal(room, member, member, regen);
  }
}

function fight(member: Member): void {
  const kind = weaponKind(member);
  const { band } = member.focus;
  if (member.level < FOCUS.first_level || member.level >= MAX_LEVEL) return;
  const going = kindsIn(band);
  if (band === FocusBand.Broken || going.includes(kind)) return;
  member.focus.band = going.length < mostFocused(member.boons) ? band | bandOf(kind) : FocusBand.Broken;
  member.outbox.push({ type: 'Focus', ...member.focus });
}

function aim(room: Room, member: Member, target: number, range: number): Foe | null {
  const foe = room.foes.get(target);
  const code = isInTown(member.x, member.y)
    ? RejectCode.NotInTown
    : !foe
      ? RejectCode.NotFound
      : distance(member, foe) > range
        ? RejectCode.OutOfRange
        : null;
  if (code !== null) member.outbox.push({ type: 'Reject', code });
  return code === null ? foe! : null;
}

/** 고른 사람, 없으면 사거리 안에서 체력 비율이 가장 낮은 사람. */
function patient(room: Room, member: Member, target: number, range: number): Member | null {
  const chosen = room.members.get(target);
  if (chosen) {
    if (distance(chosen, member) <= range) return chosen;
    member.outbox.push({ type: 'Reject', code: RejectCode.OutOfRange });
    return null;
  }
  const ratio = (one: Member) => one.hp / fullOf(one).hp;
  return [...room.members.values()]
    .filter((one) => one.revivesAt === null && distance(one, member) <= range)
    .sort((a, b) => ratio(a) - ratio(b) || distance(a, member) - distance(b, member))[0]!;
}

/**
 * `arc`와 `line`은 바라보는 쪽만, `circle`은 둘레를, `screen`은 화면 전체를 모두 때린다.
 * 나머지는 고른 것 하나, 허공에 썼으면 가리킨 칸에 서 있는 것만 맞는다.
 */
function reached(room: Room, member: Member, skill: Skill, center: Spot): Foe[] {
  const foes = [...room.foes.values()];
  const { shape, size } = skill;
  if (shape === 'screen') return foes.filter((foe) => isOnScreenOf(member, foe));
  if (shape === 'circle') return foes.filter((foe) => distance(foe, center) <= size);
  if (shape !== 'arc' && shape !== 'line') return foes.filter((foe) => distance(foe, center) === 0);
  const [dx, dy] = [center.x - member.x, center.y - member.y];
  const flat = Math.abs(dx) >= Math.abs(dy);
  return foes.filter((foe) => {
    const [ahead, aside] = flat
      ? [(foe.x - member.x) * Math.sign(dx), foe.y - member.y]
      : [(foe.y - member.y) * Math.sign(dy), foe.x - member.x];
    if (foe === center) return true;
    if (ahead > size || Math.abs(aside) > size) return false;
    return shape === 'arc' ? ahead >= 0 : ahead > 0 && aside === 0;
  });
}

/** 때리거나 스킬을 쓸 때는 대상 쪽으로 돌아선다. */
function face(member: Member, to: Spot): void {
  member.dir = facing(to.x - member.x, to.y - member.y, member.dir);
}

/** `from`에서 `dir` 쪽으로 `tiles`칸 앞. */
function ahead({ x, y }: Spot, dir: number, tiles: number): Spot {
  const [dx, dy] = DELTA[dir]!;
  return { x: x + dx * tiles, y: y + dy * tiles };
}

/** 이동 스킬로 `to`까지 간다. 지나는 칸을 모두 밟은 것으로 치고, 보던 쪽은 그대로 본다. */
function stride(room: Room, member: Member, skill: Skill, to: Spot): void {
  const [dx, dy] = DELTA[strideDir(skill, member.dir)]!;
  member.steps = [];
  while (member.x !== to.x || member.y !== to.y) {
    member.x += dx;
    member.y += dy;
    visit(member);
  }
  room.broadcast({ type: 'Teleport', id: member.id, x: member.x, y: member.y });
}

function beside(from: Member, to: Spot): Spot {
  return { x: to.x - Math.sign(to.x - from.x), y: to.y - Math.sign(to.y - from.y) };
}

function hasFoeEffect({ target, effects }: Skill): boolean {
  return target === 'self' && effects.some(({ to }) => to === 'target');
}

function attackOf(member: Member): number {
  return fullOf(member).atk * (1 + strengthOf(member, 'atk_up'));
}

function strike(room: Room, member: Member, foe: Foe, power: number, kind: number): Foe {
  return wound(room, member, foe, Math.floor(attackOf(member) * power), kind);
}

/** `power`는 방어력을 빼기 전의 피해. */
function wound(room: Room, member: Member, foe: Foe, power: number, kind: number): Foe {
  const { def } = MONSTERS.get(foe.kind)!;
  const amount = Math.max(1, power - Math.floor(def * (1 - strengthOf(foe, 'def_down'))));
  foe.hp = Math.max(0, foe.hp - amount);
  foe.anger = member;
  const hp_pct = percentOf(foe.hp, foe.maxHp);
  room.broadcast({ type: 'Hit', src: member.id, dst: foe.id, amount, kind, hp_pct });
  return foe;
}

function help(room: Room, member: Member, person: Member, name: string, value: number, ms: number): void {
  if (name === 'heal') heal(room, member, person, value);
  else if (name === 'mana') {
    const { mp } = fullOf(person);
    person.mp = Math.min(mp, person.mp + Math.floor(mp * value));
    person.outbox.push(statsOf(person));
  } else if (ms > 0) afflict(room, person, name, value, ms, member.id);
}

function heal(room: Room, by: Member, person: Member, ratio: number): void {
  const { hp } = fullOf(person);
  const amount = Math.min(hp - person.hp, Math.floor(hp * ratio));
  if (amount === 0) return;
  person.hp += amount;
  const hp_pct = percentOf(person.hp, hp);
  room.broadcast({ type: 'Hit', src: by.id, dst: person.id, amount, kind: HitKind.Heal, hp_pct });
  person.outbox.push(statsOf(person));
}

function expire(room: Room, target: Member | Foe): void {
  for (const [status, { until }] of target.statuses) {
    if (room.tick >= until) target.statuses.delete(status);
  }
}

function readyAt(member: Member, key: number): number {
  return member.cooldowns.get(key) ?? 0;
}

/** 맞은 몬스터 가운데 죽은 것과, 그래서 얻은 것을 알린다. 보상은 나누지 않고 마지막에 때린 사람이 받는다. */
function settle(room: Room, member: Member, hits: Foe[]): void {
  const before = member.level;
  const dead = hits.filter(({ id, hp }) => hp === 0 && room.foes.has(id));
  for (const { id } of dead) {
    room.foes.delete(id);
    room.broadcast({ type: 'Death', id });
  }
  for (const { kind } of dead) {
    const { level } = MONSTERS.get(kind)!;
    const exp = 5 + 3 * level;
    member.exp += exp;
    member.gold += level;
    member.outbox.push({ type: 'Reward', exp, gold: level, help: false });
  }
  while (member.level < MAX_LEVEL && member.exp >= needOf(member.level)) {
    member.exp -= needOf(member.level);
    member.level += 1;
    finishBand(member);
  }
  if (member.level > before) {
    const { hp, mp } = fullOf(member);
    Object.assign(member, { hp, mp });
    room.broadcast({ type: 'LevelUp', id: member.id, level: member.level });
    member.outbox.push({ type: 'Focus', ...member.focus });
  }
  member.outbox.push(statsOf(member));
}

/** 10, 20, 30레벨이 되면 이번 구간을 끝낸다. */
function finishBand({ level, focus }: Member): void {
  if (level % FOCUS.levels_per_band !== 0) return;
  for (const kind of kindsIn(focus.band)) {
    focus.counts[kind - 1] = Math.min(FOCUS.max, focus.counts[kind - 1]! + 1);
  }
  focus.band = FocusBand.None;
}
