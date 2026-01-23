import { type ClientMsg, RejectCode, type ServerMsg } from '../net/protocol';
import { type Skill, jobOf, skillsOf } from './data';
import { TICK_MS, facing } from './motion';
import { distance, nearest, nextNearest } from './targeting';
import type { Monster, World } from './world';
import { isInTown } from './zones';

/** 서버는 이만큼 일찍 온 요청까지 기다렸다가 처리해 준다. */
const EARLY_MS = 2 * TICK_MS;
/** 스킬을 쓰면 기본 공격도 이만큼 쉰다. */
const SKILL_REST_MS = 5 * TICK_MS;
/** 프레임 경계 때문에 생긴 이 정도 틈은 메워서 공격 간격이 늘어지지 않게 한다. */
const CONTINUOUS_GAP_MS = 50;
/** 방금 움직인 대상은 서버가 1칸 더 봐준다. 요청이 가는 시간을 빼고 잡은 값이다. */
const MOVED_SLACK_MS = 200;
/** 거절된 공격은 한 번 간격을 다 기다리지 않고 다시 해 본다. */
const RETRY_MS = 300;
/** 이 안에 스킬의 답이 오지 않으면 사라진 것으로 본다. */
const ANSWER_MS = 1000;
/** 돌아가는 몬스터는 때릴 수 없다. 이만큼은 저절로 고르지 않는다. */
const EVADE_MS = 3000;

/** 저절로 고른 대상은 이보다 멀어지면 놓는다. 이미 지나온 몬스터가 화면 위에 남지 않게 한다. */
const LOSE_TILES = 10;

/** 보내 봐야 거절될 요청을 막은 이유. 서버의 거절 코드에 화면에서만 아는 것을 더했다. */
export const Refusal = { ...RejectCode, NoTarget: 100, TargetFar: 101 } as const;
export type Refusal = (typeof Refusal)[keyof typeof Refusal];

export type Order =
  | Extract<ClientMsg, { type: 'Attack' | 'Skill' }>
  | { type: 'Refused'; reason: Refusal };

export interface Cooldown {
  start: number;
  ms: number;
}

const refused = (reason: Refusal): Order => ({ type: 'Refused', reason });

/** 내 공격. 무엇을 언제 때릴지 정하고, 되는지는 서버의 답을 따른다. */
export class Combat {
  /** 스킬 단추마다 마지막으로 시작된 재사용 대기. */
  readonly cooldowns: (Cooldown | null)[] = [null, null, null];

  private picked: Monster | null = null;
  /** 유저가 직접 골랐으면 멀어져도 다른 몬스터로 바꾸지 않는다. */
  private chosen = false;
  private attackReadyAt = 0;
  private awaiting: number[] = [0, 0, 0];
  private last: { type: 'Attack' | 'Skill'; target: Monster | null } | null = null;

  constructor(private readonly world: World) {}

  get target(): Monster | null {
    const { picked, world } = this;
    // 번호는 다시 쓰이므로 같은 번호의 다른 몬스터로 이어지지 않게 한다.
    if (!picked || world.entities.get(picked.id) !== picked) return null;
    return this.chosen || distance(world.me, picked.motion) <= LOSE_TILES ? picked : null;
  }

  select(monster: Monster | null): void {
    this.picked = monster;
    this.chosen = monster !== null;
  }

  selectNext(accepts: (monster: Monster) => boolean): void {
    const { entities, me } = this.world;
    this.select(nextNearest(entities.values(), me, this.target, accepts));
  }

  /** 아직 때릴 수 없는 때면 null. */
  attack(now: number): Order | null {
    const { self, me } = this.world;
    if (!self || self.dead || now < this.attackReadyAt) return null;
    if (isInTown(me.x, me.y)) return refused(Refusal.NotInTown);
    const job = jobOf(self.job);
    const target = this.aim(job.range, now);
    if (typeof target === 'number') return refused(target);
    this.face(target, now);
    const late = now - this.attackReadyAt;
    this.attackReadyAt = (late < CONTINUOUS_GAP_MS ? now - late : now) + job.attack_ticks * TICK_MS;
    this.last = { type: 'Attack', target };
    return { type: 'Attack', target: target.id };
  }

  /** 답을 기다리는 중이거나 쓰러져 있으면 null. */
  skill(slot: number, now: number): Order | null {
    const { self, stats, me } = this.world;
    if (!self || !stats || self.dead) return null;
    const skill = skillsOf(self.job)[slot];
    if (!skill || now < this.awaiting[slot]!) return null;
    if (stats.level < skill.level) return refused(Refusal.SkillLocked);
    const cooldown = this.cooldowns[slot];
    if (cooldown && now < cooldown.start + cooldown.ms - EARLY_MS) return refused(Refusal.Cooldown);
    if (stats.mp < skill.mp) return refused(Refusal.NotEnoughMp);
    if (skill.power > 0 && isInTown(me.x, me.y)) return refused(Refusal.NotInTown);
    const target = this.aimSkill(skill, now);
    if (typeof target === 'number') return refused(target);
    if (target) this.face(target, now);
    else this.world.swing(self, me.dir, now);
    this.awaiting[slot] = now + ANSWER_MS;
    this.attackReadyAt = Math.max(this.attackReadyAt, now + SKILL_REST_MS);
    this.last = { type: 'Skill', target };
    return { type: 'Skill', slot, target: target?.id ?? 0 };
  }

  apply(msg: ServerMsg, now: number): void {
    if (msg.type === 'Welcome') {
      this.select(null);
      this.cooldowns.fill(null);
      this.awaiting.fill(0);
      this.attackReadyAt = 0;
      this.last = null;
    } else if (msg.type === 'Cooldown' && msg.slot < this.cooldowns.length) {
      this.cooldowns[msg.slot] = { start: now, ms: msg.ms };
      this.awaiting[msg.slot] = 0;
    }
  }

  /** 서버가 거절했다. 유저에게 알릴 일이면 true, 누르고 있으면 저절로 풀릴 일이면 false. */
  rejected(code: number, now: number): boolean {
    const { last, chosen } = this;
    this.awaiting.fill(0);
    if (code === RejectCode.NotFound && last?.target) {
      last.target.evadingUntil = now + EVADE_MS;
      if (!chosen) this.select(null);
    }
    if (last?.type !== 'Attack') return true;
    this.attackReadyAt = Math.min(this.attackReadyAt, now + RETRY_MS);
    if (code === RejectCode.Cooldown) return false;
    return chosen || (code !== RejectCode.OutOfRange && code !== RejectCode.NotFound);
  }

  private aimSkill(skill: Skill, now: number): Monster | Refusal | null {
    return skill.target === 'enemy' ? this.aim(skill.range, now) : null;
  }

  private aim(range: number, now: number): Monster | Refusal {
    const { target, world } = this;
    if (target && this.reaches(target, range, now)) return target;
    if (target && this.chosen) return Refusal.TargetFar;
    const found = nearest(
      world.entities.values(),
      world.me,
      (monster) => now >= monster.evadingUntil && this.reaches(monster, range, now),
    );
    this.picked = found;
    this.chosen = false;
    return found ?? Refusal.NoTarget;
  }

  private reaches({ motion }: Monster, range: number, now: number): boolean {
    const { me } = this.world;
    const reach = range + (now - motion.movedAt < MOVED_SLACK_MS ? 1 : 0);
    // 서버는 아직 답하지 않은 걸음을 모를 수 있으므로 양쪽 자리에서 모두 닿아야 한다.
    const confirmed = { x: me.confirmedX, y: me.confirmedY };
    return distance(me, motion) <= reach && distance(confirmed, motion) <= reach;
  }

  private face(target: Monster, now: number): void {
    const { self, me } = this.world;
    const { x, y } = target.motion;
    this.world.swing(self!, facing(x - me.x, y - me.y, me.dir), now);
  }
}
