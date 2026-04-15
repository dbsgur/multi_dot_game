import { type ClientMsg, CooldownKey, HitKind, RejectCode, type ServerMsg } from '../net/protocol';
import {
  SKILLS, SKILL_REST_MS, type Skill, aimsAhead, isMove, isUnlocked, kindOf, skillsOf, weaponOf,
} from './data';
import { focusOf, wouldBreak } from './focus';
import { TICK_MS, facing } from './motion';
import { strideEnd } from './stride';
import { distance, isOnScreenOf, nearest, nextNearest } from './targeting';
import type { Character, Cooldown, Monster, Person, World } from './world';
import { isInTown } from './zones';

/** 서버는 이만큼 일찍 온 요청까지 기다렸다가 처리해 준다. */
const EARLY_MS = 2 * TICK_MS;
/** 쉬는 시간은 보낸 때부터 세므로, 가는 시간이 흔들려도 너무 이르지 않게 조금만 당긴다. */
const REST_EARLY_MS = TICK_MS;
/** 곧 쓸 수 있는 스킬이나 곧 닿을 치유를 누르면 이만큼까지는 기다렸다가 내보낸다. */
const QUEUE_MS = 600;
/** 나갈 때가 됐는데 프레임이 밀렸으면 이만큼은 봐준다. 더 늦으면 잊고 있던 스킬이다. */
const LATE_MS = 100;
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
export const Refusal = {
  ...RejectCode, NoTarget: 100, TargetFar: 101, AllyFar: 102, Blocked: 103,
} as const;
export type Refusal = (typeof Refusal)[keyof typeof Refusal];

export type Order =
  | Extract<ClientMsg, { type: 'Attack' | 'Skill' | 'Swap' | 'UsePotion' }>
  | { type: 'Refused'; reason: Refusal };

const refused = (reason: Refusal): Order => ({ type: 'Refused', reason });

/** 한두 걸음 걸으면 풀릴 이유인지. 적에게 쓰는 스킬은 맞힐 것이 없어도 허공에 나가므로 치유뿐이다. */
const isPassing = (order: Order) => order.type === 'Refused' && order.reason === Refusal.AllyFar;

/** 쓸 수 있게 되기를 기다리는 스킬. */
interface Queued {
  skill: Skill;
  /** 고른 사람이 닿기를 이때까지만 기다린다. */
  until: number;
  /** 닿지 않는다고 이미 알렸는지. */
  told: boolean;
}

/** 바꾸기를 보내고 새 무기를 기다리는 중. */
interface Swapping {
  /** 답을 포기할 때. */
  until: number;
  /** 싸우면 전념이 끝나는 무기면, 경고를 읽기 전에 나가지 않게 누른 칸을 잊는다. */
  forgets: boolean;
  /** 그동안 마지막으로 누른 스킬 칸. */
  slot: number | null;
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
  private swapping: Swapping | null = null;
  /** 바꾸는 동안 누른 칸. 새 무기를 들었으니 이제 누른 것으로 친다. */
  private pressed: { slot: number; until: number } | null = null;
  /** 몬스터가 나를 마지막으로 때린 때. */
  private readonly struckAt = new WeakMap<Monster, number>();
  /** 답을 기다리는 요청. 열쇠는 스킬 id나 `CooldownKey`, 값은 포기할 때. */
  private readonly awaiting = new Map<number, number>();
  private last: { type: 'Attack' | 'Skill' | 'Other'; target: Monster | null; skill?: Skill } | null = null;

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

  /** `slot`은 스킬 칸의 순서(0~9). 곧 쓸 수 있으면 기다렸다 내보내고 지금은 null. */
  skill(slot: number, now: number): Order | null {
    const { self, stats, focus } = this.world;
    const { swapping } = this;
    this.queued = null;
    if (!self || !stats || self.dead) return null;
    if (swapping && now < swapping.until) {
      // 스킬 번호가 무기마다 달라 옛 무기의 것을 보내면 거절된다.
      if (!swapping.forgets) swapping.slot = slot;
      return null;
    }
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

  /** 새 무기로 이제 누른 것이 될 칸. */
  get pressedSlot(): number | null {
    return this.pressed?.slot ?? null;
  }

  /** 기다리던 스킬을 쓸 때가 됐으면 내보낸다. 프레임마다 부른다. */
  flush(now: number): Order | null {
    const { queued, pressed, world } = this;
    if (pressed) {
      this.pressed = null;
      return now < pressed.until ? this.skill(pressed.slot, now) : null;
    }
    if (!queued || now < this.readyAt(queued.skill)) return null;
    this.queued = null;
    if (!world.self || world.self.dead || this.isBarred(queued.skill)) return null;
    // 앞 스킬의 답이 늦어 더 기다리게 된 것은 오래된 것이 아니다.
    const due = queued.told ? queued.until : Math.max(queued.until, this.readyAt(queued.skill)) + LATE_MS;
    if (now >= due) return null;
    const order = this.castOrWait(queued, now);
    return order.type === 'Refused' && queued.told ? null : order;
  }

  /** `slot` 칸의 무기를 손에 든다. */
  swap(slot: number, now: number): Order | null {
    const next = this.world.worn(slot);
    if (!next) return refused(Refusal.NoSpare);
    const order = this.use(CooldownKey.Swap, { type: 'Swap', slot }, now);
    if (order?.type === 'Swap') {
      this.halt();
      this.swapping = { until: now + ANSWER_MS, forgets: this.endsFocus(kindOf(next.item)), slot: null };
    }
    return order;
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

  /**
   * 몬스터를 골라 두었는데 이 스킬로 맞힐 것이 없는지. 바라보는 쪽으로 쓰는 무기는 앞에 닿는 것이 없을 때,
   * 나머지는 고른 것이 닿지 않고 대신 때릴 것도 없을 때다. 그래도 누르면 허공에 나간다.
   */
  isFar(skill: Skill, now: number): boolean {
    const { target } = this;
    if (skill.target !== 'enemy' || target === null) return false;
    if (aimsAhead(weaponOf(skill.weapon))) return this.ahead(skill.range, now) === null;
    return !this.reaches(target, skill.range, now) && this.striker(skill.range, now) === null;
  }

  /** 이동 스킬로 가려는 쪽이 막혀 한 칸도 갈 수 없는지. */
  isBlocked(skill: Skill): boolean {
    const { me, map } = this.world;
    return isMove(skill) && strideEnd(skill, me, me.dir, (x, y) => map.isWalkable(x, y)) === null;
  }

  /** 기다리던 스킬을 버린다. */
  halt(): void {
    this.queued = null;
    this.pressed = null;
    if (this.swapping) this.swapping.slot = null;
  }

  apply(msg: ServerMsg, now: number): void {
    if (msg.type === 'Welcome') {
      this.select(null);
      this.awaiting.clear();
      this.attackReadyAt = 0;
      this.skillReadyAt = 0;
      this.swapping = null;
      this.halt();
      this.rest = null;
      this.last = null;
    } else if (msg.type === 'Weapon' && msg.id === this.world.self?.id) {
      this.queued = null;
      this.swapped(now);
    } else if (msg.type === 'Hit') {
      if (msg.dst !== this.world.self?.id || msg.kind === HitKind.Heal) return;
      const by = this.world.entities.get(msg.src);
      if (by?.kind === 'monster') this.struckAt.set(by, now);
    } else if (msg.type === 'Cooldown') {
      const asked = this.awaiting.delete(msg.skill);
      // 똑같은 무기끼리 바꾸면 `Weapon`이 오지 않는다.
      if (msg.skill === CooldownKey.Swap) this.swapped(now);
      if (!asked || !SKILLS.has(msg.skill)) return;
      // 서버가 기다렸다 받아들였으면 쉬는 시간도 그만큼 늦게 끝난다.
      const readyAt = now + SKILL_REST_MS - EARLY_MS;
      this.skillReadyAt = Math.max(this.skillReadyAt, readyAt);
      this.attackReadyAt = Math.max(this.attackReadyAt, readyAt);
    }
  }

  /** 서버의 거절을 화면에서 아는 이유로 바꾼다. 이동 스킬이 닿지 않는다는 것은 길이 막혔다는 뜻이다. */
  reasonOf(code: number): number {
    const { last } = this;
    const moved = last?.type === 'Skill' && last.skill !== undefined && isMove(last.skill);
    return moved && code === RejectCode.OutOfRange ? Refusal.Blocked : code;
  }

  /** 서버가 거절했다. 유저에게 알릴 일이면 true, 누르고 있으면 저절로 풀릴 일이면 false. */
  rejected(code: number, now: number): boolean {
    const { last } = this;
    // 고른 것 대신 때린 몬스터의 일은 고르지 않았을 때와 같다.
    const chosen = this.chosen && last?.target === this.picked;
    this.awaiting.clear();
    if (code === RejectCode.NoSpare || (code === RejectCode.Cooldown && last?.type === 'Other')) {
      this.swapping = null;
    }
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

  /** 새 무기를 들었다. 그동안 누른 칸은 이제 이 무기로 누른 것으로 친다. */
  private swapped(now: number): void {
    const { swapping } = this;
    this.swapping = null;
    if (!swapping || swapping.slot === null || now >= swapping.until) return;
    this.pressed = { slot: swapping.slot, until: now + QUEUE_MS };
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

  /** 치유할 사람이 닿지 않으면 까닭을 돌려주고 잠깐 기다린다. 그사이 닿으면 `flush`가 내보낸다. */
  private castOrWait(queued: Queued, now: number): Order {
    const order = this.cast(queued.skill, now);
    if (isPassing(order) && !this.isWary) this.queued = { ...queued, told: true };
    return order;
  }

  private cast(skill: Skill, now: number): Order {
    const { self, me } = this.world;
    const target = this.aimSkill(skill, now);
    if (typeof target === 'number') return refused(target);
    if (target && target !== self) this.face(target, now);
    // 자리만 옮기는 스킬은 때리는 자세를 하지 않는다.
    else if (!isMove(skill)) this.world.swing(self!, me.dir, now);
    this.awaiting.set(skill.id, now + ANSWER_MS);
    this.skillReadyAt = now + SKILL_REST_MS - REST_EARLY_MS;
    this.attackReadyAt = Math.max(this.attackReadyAt, now + SKILL_REST_MS);
    this.rest = { start: now, ms: SKILL_REST_MS };
    this.last = { type: 'Skill', target: target?.kind === 'monster' ? target : null, skill };
    return { type: 'Skill', skill: skill.id, target: target?.id ?? 0 };
  }

  private aimSkill(skill: Skill, now: number): Character | Refusal | null {
    if (skill.target === 'enemy') {
      // 맞힐 것이 없으면 대상 없이 보낸다. 서버가 바라보는 쪽의 허공에 쓴다.
      return aimsAhead(weaponOf(skill.weapon)) ? this.aimAhead(skill.range, now) : this.foe(skill.range, now);
    }
    if (skill.shape === 'screen' && !this.hasFoeOnScreen(now)) return Refusal.NoTarget;
    if (this.isBlocked(skill)) return Refusal.Blocked;
    const { ally } = this;
    // 고른 사람이 없으면 서버가 가장 다친 사람을 고른다.
    if (skill.target !== 'ally' || !ally || ally.dead) return null;
    return this.reaches(ally, skill.range, now) ? ally : Refusal.AllyFar;
  }

  /** 화면 전체를 때리는 스킬에 맞을 몬스터가 보이는지. 헛되이 체력을 버리고 몇 분을 기다리지 않게 한다. */
  private hasFoeOnScreen(now: number): boolean {
    const { entities, me, effects } = this.world;
    // 가장자리에 반쯤 걸친 칸까지 보이는 것으로 친다.
    const seen = { x: effects.view.x + 0.5, y: effects.view.y + 0.5 };
    return [...entities.values()].some(
      (entity) =>
        entity.kind === 'monster' && now >= entity.evadingUntil && isOnScreenOf(me, entity.motion, seen),
    );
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

  /** 기본 공격처럼 고르되, 닿는 것이 없으면 null. */
  private foe(range: number, now: number): Monster | null {
    const found = this.aim(range, now);
    return typeof found === 'number' ? null : found;
  }

  /** 바라보는 쪽의 몬스터만 맞는다. 직접 고른 것이 앞에 없으면 그대로 둔 채 앞의 것을 때린다. 없으면 null. */
  private aimAhead(range: number, now: number): Monster | null {
    const found = this.ahead(range, now);
    if (found && !(this.target && this.chosen)) this.pick(found, false);
    return found;
  }

  /** 바라보는 쪽에서 닿는 몬스터. 고른 것이 거기 있으면 그것, 아니면 가장 가까운 것. */
  private ahead(range: number, now: number): Monster | null {
    const { target, world } = this;
    const hits = (monster: Monster) =>
      now >= monster.evadingUntil && this.isAhead(monster) && this.reaches(monster, range, now);
    return target && hits(target) ? target : nearest(world.entities.values(), world.me, hits);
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
    const { self } = this.world;
    return self !== null && this.endsFocus(kindOf(self.weapon));
  }

  /** 이 종류의 무기로 싸우면 이어 가던 전념이 끝나는지. */
  private endsFocus(kind: number): boolean {
    const { stats, focus } = this.world;
    return stats !== null && wouldBreak(focus, stats.level, kind);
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

  /** 서버가 이 몬스터를 보려고 나를 돌리지 않는지. `reaches`처럼 양쪽 자리에서 모두 그래야 한다. */
  private isAhead({ motion }: Monster): boolean {
    const { me } = this.world;
    const faces = (x: number, y: number) => facing(motion.x - x, motion.y - y, me.dir) === me.dir;
    return faces(me.x, me.y) && faces(me.confirmedX, me.confirmedY);
  }

  private face(target: Character, now: number): void {
    const { self, me } = this.world;
    const { x, y } = this.world.placeOf(target);
    this.world.swing(self!, facing(x - me.x, y - me.y, me.dir), now);
  }
}
