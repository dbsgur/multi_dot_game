import { type ClientMsg, CooldownKey, HitKind, RejectCode, type ServerMsg, Slot } from '../net/protocol';
import { SKILLS, SKILL_REST_MS, type Skill, isUnlocked, kindOf, skillsOf, weaponOf } from './data';
import { focusOf, wouldBreak } from './focus';
import { TICK_MS, facing } from './motion';
import { distance, nearest, nextNearest } from './targeting';
import type { Character, Cooldown, Monster, Person, World } from './world';
import { isInTown } from './zones';

/** 서버는 이만큼 일찍 온 요청까지 기다렸다가 처리해 준다. */
const EARLY_MS = 2 * TICK_MS;
/** 쉬는 시간은 보낸 때부터 세므로, 가는 시간이 흔들려도 너무 이르지 않게 조금만 당긴다. */
const REST_EARLY_MS = TICK_MS;
/** 곧 쓸 수 있거나 곧 닿을 스킬을 누르면 이만큼까지는 기다렸다가 내보낸다. */
const QUEUE_MS = 600;
/** 프레임 경계 때문에 생긴 이 정도 틈은 메워서 공격 간격이 늘어지지 않게 한다. */
const CONTINUOUS_GAP_MS = 50;
/** 방금 움직인 대상은 서버가 1칸 더 봐준다. 요청이 가는 시간을 빼고 잡은 값이다. */
const MOVED_SLACK_MS = 200;
/** 거절된 공격은 한 번 간격을 다 기다리지 않고 다시 해 본다. */
const RETRY_MS = 300;
/** 이 안에 답이 오지 않으면 사라진 것으로 본다. */
const ANSWER_MS = 1000;
/** 고른 몬스터가 멀면 이 안에 나를 때린 몬스터를 대신 때린다. */
const STRUCK_MS = 3000;
/** 돌아가는 몬스터는 때릴 수 없다. 이만큼은 저절로 고르지 않는다. */
const EVADE_MS = 3000;

/** 저절로 고른 대상은 이보다 멀어지면 놓는다. 이미 지나온 몬스터가 화면 위에 남지 않게 한다. */
const LOSE_TILES = 10;

/** 보내 봐야 거절될 요청을 막은 이유. 서버의 거절 코드에 화면에서만 아는 것을 더했다. */
export const Refusal = { ...RejectCode, NoTarget: 100, TargetFar: 101, AllyFar: 102 } as const;
export type Refusal = (typeof Refusal)[keyof typeof Refusal];

export type Order =
  | Extract<ClientMsg, { type: 'Attack' | 'Skill' | 'Swap' | 'UsePotion' }>
  | { type: 'Refused'; reason: Refusal };

const refused = (reason: Refusal): Order => ({ type: 'Refused', reason });

/** 한두 걸음이면 풀릴 이유. */
const isTooFar = (order: Order) =>
  order.type === 'Refused' &&
  (order.reason === Refusal.NoTarget || order.reason === Refusal.TargetFar || order.reason === Refusal.AllyFar);

/** 쓸 수 있게 되기를 기다리는 스킬. */
interface Queued {
  skill: Skill;
  /** 닿기를 이때까지만 기다린다. */
  until: number;
  /** 닿지 않는다고 이미 알렸는지. */
  told: boolean;
}

/** 내 공격. 무엇을 언제 때릴지 정하고, 되는지는 서버의 답을 따른다. */
export class Combat {
  /** 스킬을 쓰고 모든 공격이 함께 쉬는 시간. */
  rest: Cooldown | null = null;

  private picked: Monster | null = null;
  /** 유저가 직접 골랐으면 멀어져도 다른 몬스터로 바꾸지 않는다. */
  private chosen = false;
  private friend: Person | null = null;
  private attackReadyAt = 0;
  private skillReadyAt = 0;
  private queued: Queued | null = null;
  /** 몬스터가 나를 마지막으로 때린 때. */
  private readonly struckAt = new WeakMap<Monster, number>();
  /** 답을 기다리는 요청. 열쇠는 스킬 id나 `CooldownKey`, 값은 포기할 때. */
  private readonly awaiting = new Map<number, number>();
  private last: { type: 'Attack' | 'Skill' | 'Other'; target: Monster | null } | null = null;

  constructor(private readonly world: World) {}

  /** 때릴 몬스터. */
  get target(): Monster | null {
    const { picked, world } = this;
    // 번호는 다시 쓰이므로 같은 번호의 다른 몬스터로 이어지지 않게 한다.
    if (!picked || world.entities.get(picked.id) !== picked) return null;
    return this.chosen || distance(world.me, picked.motion) <= LOSE_TILES ? picked : null;
  }

  /** 치유하려고 고른 사람. 때릴 몬스터와 따로 고르므로 싸우면서 치유할 수 있다. */
  get ally(): Person | null {
    const { friend, world } = this;
    return friend && world.find(friend.id) === friend ? friend : null;
  }

  /** 몬스터와 사람은 따로 고른다. null이면 둘 다 놓는다. */
  select(character: Character | null): void {
    this.forgetFar();
    if (character && character.kind !== 'monster') {
      this.friend = character;
      return;
    }
    this.pick(character, character !== null);
    if (!character) this.friend = null;
  }

  selectNext(accepts: (monster: Monster) => boolean): void {
    this.forgetFar();
    const { entities, me } = this.world;
    const next = nextNearest(entities.values(), me, this.target, accepts);
    this.pick(next, next !== null);
  }

  /** 아직 때릴 수 없는 때면 null. */
  attack(now: number): Order | null {
    const { self, me } = this.world;
    if (!self || self.dead || now < this.attackReadyAt) return null;
    if (isInTown(me.x, me.y)) return refused(Refusal.NotInTown);
    const weapon = weaponOf(kindOf(self.weapon));
    const target = this.aim(weapon.range, now);
    if (typeof target === 'number') return refused(target);
    this.face(target, now);
    const late = now - this.attackReadyAt;
    const haste = self.statuses.valueOf('haste', now) ?? 0;
    const interval = Math.ceil((weapon.attack_ticks * (100 - haste)) / 100) * TICK_MS;
    this.attackReadyAt = (late < CONTINUOUS_GAP_MS ? now - late : now) + interval;
    this.last = { type: 'Attack', target };
    return { type: 'Attack', target: target.id };
  }

  /** `slot`은 숫자 키의 순서(0~7). 곧 쓸 수 있으면 기다렸다 내보내고 지금은 null. */
  skill(slot: number, now: number): Order | null {
    const { self, stats, focus } = this.world;
    this.queued = null;
    if (!self || !stats || self.dead) return null;
    const kind = kindOf(self.weapon);
    const skill = skillsOf(kind)[slot];
    if (!skill || now < (this.awaiting.get(skill.id) ?? 0)) return null;
    if (!isUnlocked(skill, stats.level, focusOf(focus, kind))) return refused(Refusal.SkillLocked);
    const wait = this.readyAt(skill) - now;
    if (wait > QUEUE_MS) return refused(Refusal.Cooldown);
    if (stats.mp < skill.mp) return refused(Refusal.NotEnoughMp);
    if (this.isBarred(skill)) return refused(Refusal.NotInTown);
    const until = now + QUEUE_MS;
    if (wait > 0) {
      this.queued = { skill, until, told: false };
      return null;
    }
    return this.castOrWait({ skill, until, told: false }, now);
  }

  /** 기다리던 스킬을 쓸 때가 됐으면 내보낸다. 프레임마다 부른다. */
  flush(now: number): Order | null {
    const { queued, world } = this;
    if (!queued || now < this.readyAt(queued.skill)) return null;
    this.queued = null;
    if (!world.self || world.self.dead || this.isBarred(queued.skill)) return null;
    if (queued.told && now >= queued.until) return null;
    const order = this.castOrWait(queued, now);
    return order.type === 'Refused' && queued.told ? null : order;
  }

  swap(now: number): Order | null {
    if (!this.world.worn(Slot.Spare)) return refused(Refusal.NoSpare);
    return this.use(CooldownKey.Swap, { type: 'Swap' }, now);
  }

  /** 0은 체력 물약, 1은 마력 물약. */
  drink(kind: 0 | 1, now: number): Order | null {
    const { stats } = this.world;
    if (!stats) return null;
    const [count, left, max] =
      kind === 0
        ? [stats.hp_potion, stats.hp, stats.max_hp]
        : [stats.mp_potion, stats.mp, stats.max_mp];
    if (count === 0) return refused(Refusal.NoPotion);
    if (left >= max) return refused(Refusal.AlreadyFull);
    const key = kind === 0 ? CooldownKey.HpPotion : CooldownKey.MpPotion;
    return this.use(key, { type: 'UsePotion', kind }, now);
  }

  /** 고른 몬스터가 이 스킬이 닿지 않는 곳에 있고, 대신 때릴 것도 없는지. */
  isFar({ target: aims, range }: Skill, now: number): boolean {
    const { target } = this;
    if (aims !== 'enemy' || target === null || this.reaches(target, range, now)) return false;
    return this.striker(range, now) === null;
  }

  /** 기다리던 스킬을 버린다. */
  halt(): void {
    this.queued = null;
  }

  apply(msg: ServerMsg, now: number): void {
    if (msg.type === 'Welcome') {
      this.select(null);
      this.awaiting.clear();
      this.attackReadyAt = 0;
      this.skillReadyAt = 0;
      this.queued = null;
      this.rest = null;
      this.last = null;
    } else if (msg.type === 'Weapon' && msg.id === this.world.self?.id) this.halt();
    else if (msg.type === 'Hit') {
      if (msg.dst !== this.world.self?.id || msg.kind === HitKind.Heal) return;
      const by = this.world.entities.get(msg.src);
      if (by?.kind === 'monster') this.struckAt.set(by, now);
    }
    else if (msg.type === 'Cooldown' && this.awaiting.delete(msg.skill) && SKILLS.has(msg.skill)) {
      // 서버가 기다렸다 받아들였으면 쉬는 시간도 그만큼 늦게 끝난다.
      const readyAt = now + SKILL_REST_MS - EARLY_MS;
      this.skillReadyAt = Math.max(this.skillReadyAt, readyAt);
      this.attackReadyAt = Math.max(this.attackReadyAt, readyAt);
    }
  }

  /** 서버가 거절했다. 유저에게 알릴 일이면 true, 누르고 있으면 저절로 풀릴 일이면 false. */
  rejected(code: number, now: number): boolean {
    const { last } = this;
    // 고른 것 대신 때린 몬스터의 일은 고르지 않았을 때와 같다.
    const chosen = this.chosen && last?.target === this.picked;
    this.awaiting.clear();
    if (code === RejectCode.NotFound && last?.target) {
      last.target.evadingUntil = now + EVADE_MS;
      if (!this.chosen) this.pick(null, false);
    }
    if (!last || last.type === 'Other') return true;
    this.attackReadyAt = Math.min(this.attackReadyAt, now + RETRY_MS);
    if (last.type === 'Skill') {
      this.skillReadyAt = now;
      this.rest = null;
      return true;
    }
    if (code === RejectCode.Cooldown) return false;
    return chosen || (code !== RejectCode.OutOfRange && code !== RejectCode.NotFound);
  }

  /** 닿기를 기다리던 스킬은 대상을 바꾸면 버린다. */
  private forgetFar(): void {
    if (this.queued?.told) this.queued = null;
  }

  private pick(monster: Monster | null, chosen: boolean): void {
    this.picked = monster;
    this.chosen = chosen;
  }

  private use(key: number, order: Order, now: number): Order | null {
    const { self, cooldowns } = this.world;
    if (!self || self.dead || now < (this.awaiting.get(key) ?? 0)) return null;
    const cooldown = cooldowns.get(key);
    if (cooldown && now < cooldown.start + cooldown.ms) return refused(Refusal.Cooldown);
    this.awaiting.set(key, now + ANSWER_MS);
    this.last = { type: 'Other', target: null };
    return order;
  }

  /** 이 스킬을 보내도 되는 가장 이른 때. */
  private readyAt({ id }: Skill): number {
    const cooldown = this.world.cooldowns.get(id);
    const own = cooldown ? cooldown.start + cooldown.ms - EARLY_MS : 0;
    return Math.max(own, this.skillReadyAt);
  }

  /** 마을에서 쓸 수 없는 스킬을 마을에서 쓰려는지. */
  private isBarred({ power, target }: Skill): boolean {
    const { me } = this.world;
    return (power > 0 || target === 'enemy') && isInTown(me.x, me.y);
  }

  /** 닿지 않으면 까닭을 돌려주고 잠깐 기다린다. 그사이 닿으면 `flush`가 내보낸다. */
  private castOrWait(queued: Queued, now: number): Order {
    const order = this.cast(queued.skill, now);
    if (isTooFar(order) && !this.isWary) this.queued = { ...queued, told: true };
    return order;
  }

  private cast(skill: Skill, now: number): Order {
    const { self, me } = this.world;
    const target = this.aimSkill(skill, now);
    if (typeof target === 'number') return refused(target);
    if (target && target !== self) this.face(target, now);
    else this.world.swing(self!, me.dir, now);
    this.awaiting.set(skill.id, now + ANSWER_MS);
    this.skillReadyAt = now + SKILL_REST_MS - REST_EARLY_MS;
    this.attackReadyAt = Math.max(this.attackReadyAt, now + SKILL_REST_MS);
    this.rest = { start: now, ms: SKILL_REST_MS };
    this.last = { type: 'Skill', target: target?.kind === 'monster' ? target : null };
    return { type: 'Skill', skill: skill.id, target: target?.id ?? 0 };
  }

  private aimSkill(skill: Skill, now: number): Character | Refusal | null {
    if (skill.target === 'enemy') return this.aim(skill.range, now);
    const { ally } = this;
    // 고른 사람이 없으면 서버가 가장 다친 사람을 고른다.
    if (skill.target !== 'ally' || !ally || ally.dead) return null;
    return this.reaches(ally, skill.range, now) ? ally : Refusal.AllyFar;
  }

  private aim(range: number, now: number): Monster | Refusal {
    const { target, world } = this;
    if (target && this.reaches(target, range, now)) return target;
    if (target && this.chosen) return this.striker(range, now) ?? Refusal.TargetFar;
    const found = nearest(
      world.entities.values(),
      world.me,
      (monster) => now >= monster.evadingUntil && this.reaches(monster, range, now),
    );
    // 이 스킬만 닿지 않는 것일 수 있으므로, 닿는 몬스터가 없으면 고른 것을 그대로 둔다.
    if (found) this.pick(found, false);
    return found ?? Refusal.NoTarget;
  }

  /** 조금 전에 나를 때렸고 닿는 곳에 있는 가장 가까운 몬스터. */
  private striker(range: number, now: number): Monster | null {
    if (this.isWary) return null;
    return nearest(
      this.world.entities.values(),
      this.world.me,
      (monster) =>
        now - (this.struckAt.get(monster) ?? -Infinity) <= STRUCK_MS &&
        now >= monster.evadingUntil &&
        this.reaches(monster, range, now),
    );
  }

  /** 한 대 치면 이어 가던 전념이 끝나는지. 이때는 유저가 고른 대로만 싸운다. */
  private get isWary(): boolean {
    const { self, stats, focus } = this.world;
    return self !== null && stats !== null && wouldBreak(focus, stats.level, kindOf(self.weapon));
  }

  private reaches(character: Character, range: number, now: number): boolean {
    if (character.kind === 'self') return true;
    const { motion } = character;
    const { me } = this.world;
    const reach = range + (now - motion.movedAt < MOVED_SLACK_MS ? 1 : 0);
    // 서버는 아직 답하지 않은 걸음을 모를 수 있으므로 양쪽 자리에서 모두 닿아야 한다.
    const confirmed = { x: me.confirmedX, y: me.confirmedY };
    return distance(me, motion) <= reach && distance(confirmed, motion) <= reach;
  }

  private face(target: Character, now: number): void {
    const { self, me } = this.world;
    const { x, y } = this.world.placeOf(target);
    this.world.swing(self!, facing(x - me.x, y - me.y, me.dir), now);
  }
}
