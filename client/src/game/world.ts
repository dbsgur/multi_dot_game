import {
  HitKind,
  PlayerFlag,
  type ServerFrame,
  type ServerMsg,
  type ServerMsgOf,
  StatusKind,
} from '../net/protocol';
import { MONSTERS, SKILLS, jobOf } from './data';
import { Effects, type NumberTone } from './effects';
import type { WorldMap } from './map';
import { type Pose, STEP_MS, TICK_MS, angleOf, facing } from './motion';
import { Predictor } from './predictor';
import { type Gait, RemoteMotion } from './remote-motion';
import { TickClock } from './tick-clock';

const PLAYER_GAIT: Gait = { stepMs: STEP_MS, slackMs: TICK_MS };
/** 쓰러진 몬스터가 사라지는 데 걸리는 시간. */
export const FALL_MS = 400;
/** 멀리서 때리면 불티가 날아가 닿을 때 맞은 것으로 보여 준다. */
const SPARK_MS = 110;

/** 전투 중에 바뀌는 겉모습. 시각은 모두 `performance.now()` 기준이다. */
interface Fighter {
  id: number;
  name: string;
  /** 0~100. */
  hpPct: number;
  dead: boolean;
  attackAt: number;
  attackDir: number;
  hurtAt: number;
  frozenUntil: number;
  guardUntil: number;
}

export interface Self extends Fighter {
  kind: 'self';
  job: number;
  admin: boolean;
}

export interface Player extends Fighter {
  kind: 'player';
  job: number;
  admin: boolean;
  motion: RemoteMotion;
}

export interface Monster extends Fighter {
  kind: 'monster';
  key: string;
  level: number;
  motion: RemoteMotion;
  /** 자기 자리로 돌아가느라 때릴 수 없다고 서버가 답했다. */
  evadingUntil: number;
}

export type Entity = Player | Monster;
export type Character = Self | Entity;
export type Stats = ServerMsgOf<'Stats'>;

export interface Death {
  at: number;
  /** 잃은 경험치. 바로 뒤에 오는 `Stats`를 받기 전에는 null. */
  lostExp: number | null;
}

/** 서버가 알려 준 것만으로 만든 화면 상태. 그리는 쪽은 이것을 읽기만 한다. */
export class World {
  self: Self | null = null;
  stats: Stats | null = null;
  /** 내가 쓰러져 있는 동안에만 있다. */
  death: Death | null = null;
  readonly me: Predictor;
  readonly entities = new Map<number, Entity>();
  /** 쓰러져 사라지는 중인 몬스터. 번호는 이미 끝난 것이라 `entities`에 없다. */
  fallen: { monster: Monster; at: number }[] = [];
  readonly effects = new Effects<Character>();
  private readonly clock = new TickClock();
  /** 죽기 직전까지 쌓은 경험치. */
  private expAtDeath = 0;
  /** 이번 프레임에 치유 스킬을 쓴 사람들. */
  private readonly healers = new Set<Character>();

  constructor(map: WorldMap) {
    this.me = new Predictor((x, y) => map.isWalkable(x, y));
  }

  apply({ tick, msgs }: ServerFrame, now: number): void {
    this.healers.clear();
    this.effects.prune(now);
    for (const msg of msgs) this.applyMsg(tick, msg, now);
  }

  poseOf(character: Character, now: number): Pose {
    return character.kind === 'self' ? this.me.pose(now) : character.motion.sample(now);
  }

  /** 때리는 자세를 하고 그쪽을 본다. */
  swing(attacker: Character, dir: number, now: number): void {
    attacker.attackAt = now;
    attacker.attackDir = dir;
    if (attacker.kind === 'self') this.me.dir = dir;
  }

  find(id: number): Character | undefined {
    return id === this.self?.id ? this.self : this.entities.get(id);
  }

  private applyMsg(tick: number, msg: ServerMsg, now: number): void {
    switch (msg.type) {
      case 'Welcome':
        this.self = {
          kind: 'self',
          job: msg.job,
          admin: msg.admin,
          ...fighter(msg.self_id, msg.name, 100),
        };
        this.me.spawn(msg.x, msg.y, msg.dir);
        this.stats = null;
        this.death = null;
        this.entities.clear();
        this.fallen = [];
        this.effects.clear();
        break;
      case 'EnterPlayer':
        if (msg.id === this.self?.id) break;
        this.entities.set(msg.id, {
          kind: 'player',
          job: msg.job,
          admin: (msg.flags & PlayerFlag.Admin) !== 0,
          motion: new RemoteMotion(tick, msg.x, msg.y, msg.dir, PLAYER_GAIT),
          ...fighter(msg.id, msg.name, msg.hp_pct),
          dead: (msg.flags & PlayerFlag.Dead) !== 0,
        });
        break;
      case 'EnterMonster': {
        const monster = MONSTERS.get(msg.kind);
        if (!monster) break;
        this.entities.set(msg.id, {
          kind: 'monster',
          key: monster.key,
          level: monster.level,
          evadingUntil: 0,
          // 몬스터는 서버가 정확한 간격으로 움직인다.
          motion: new RemoteMotion(tick, msg.x, msg.y, msg.dir, {
            stepMs: monster.move_ticks * TICK_MS,
            slackMs: 0,
          }),
          ...fighter(msg.id, monster.name, msg.hp_pct),
        });
        break;
      }
      case 'Leave':
        for (const id of msg.ids) this.entities.delete(id);
        break;
      case 'Moves': {
        // `Pong`은 지난 틱을 달고 아무 때나 오므로 움직임이 든 프레임으로만 시각을 맞춘다.
        this.clock.observe(tick, now);
        const at = this.clock.timeOf(tick);
        for (const { id, x, y, dir } of msg.moves) {
          this.entities.get(id)?.motion.push(tick, x, y, dir, at, now);
        }
        break;
      }
      case 'Teleport': {
        const character = this.find(msg.id);
        if (!character) break;
        if (character.kind === 'self') {
          this.me.teleport(msg.x, msg.y);
          this.death = null;
        } else character.motion.teleport(tick, msg.x, msg.y);
        if (character.dead) {
          character.dead = false;
          character.hpPct = 100;
        }
        break;
      }
      case 'StepAck':
        this.me.ack(msg.seq, msg.x, msg.y, msg.ok, now);
        break;
      case 'SkillFx':
        this.showSkill(msg, now);
        break;
      case 'Hit':
        this.hit(msg, now);
        break;
      case 'Status': {
        const character = this.find(msg.id);
        if (!character) break;
        if (msg.status === StatusKind.Frozen) character.frozenUntil = now + msg.ms;
        else if (msg.status === StatusKind.Guard) character.guardUntil = now + msg.ms;
        break;
      }
      case 'Death':
        this.die(msg.id, now);
        break;
      case 'Reward':
        if (msg.exp === 0) break;
        // 같은 틱에 쓰러지면서 얻은 경험치는 잃은 양에서 빠지지 않게 한다.
        this.expAtDeath += msg.exp;
        this.write(this.self, `+${msg.exp} 경험치`, 'gained', now);
        break;
      case 'LevelUp': {
        const character = this.find(msg.id);
        if (character) this.effects.add('levelup', now, { owner: character });
        break;
      }
      case 'Stats':
        if (this.death && this.death.lostExp === null) {
          // 쓰러진 틱에 레벨이 올랐으면 경험치가 0부터 다시 쌓여 비교할 수 없다.
          const comparable = msg.level === this.stats?.level;
          this.death.lostExp = comparable ? Math.max(0, this.expAtDeath - msg.exp) : 0;
        }
        this.stats = msg;
        if (this.self) this.self.hpPct = Math.ceil((msg.hp / msg.max_hp) * 100);
        break;
    }
  }

  private die(id: number, now: number): void {
    const character = this.find(id);
    if (!character) return;
    character.dead = true;
    character.hpPct = 0;
    if (character.kind === 'self') {
      this.death = { at: now, lostExp: null };
      this.expAtDeath = this.stats?.exp ?? 0;
    } else if (character.kind === 'monster') {
      this.entities.delete(id);
      this.fallen = this.fallen.filter(({ at }) => now - at < FALL_MS);
      // 날아가던 불티가 닿은 뒤에 쓰러진다.
      this.fallen.push({ monster: character, at: Math.max(now, character.hurtAt) });
    }
  }

  private hit({ src, dst, amount, kind, hp_pct }: ServerMsgOf<'Hit'>, now: number): void {
    const attacker = this.find(src);
    const victim = this.find(dst);
    if (victim) victim.hpPct = hp_pct;
    if (kind === HitKind.Heal) {
      if (!victim || victim.kind === 'monster') return;
      // 저절로 회복한 것도 이렇게 온다. 1초마다 오므로 막대만 채운다.
      if (!attacker || !this.healers.has(attacker)) return;
      // 시전자의 바람은 `SkillFx`에서 이미 그렸다.
      if (attacker !== victim) this.effects.add('heal', now, { owner: victim });
      if (attacker.kind === 'self' || victim.kind === 'self') {
        this.write(victim, `+${amount}`, 'healed', now);
      }
      return;
    }

    let landsAt = now;
    if (attacker && victim) {
      const from = this.poseOf(attacker, now);
      const to = this.poseOf(victim, now);
      const dir = facing(to.x - from.x, to.y - from.y, from.dir);
      // 내 자세는 때리겠다고 보낸 순간에 이미 했다.
      if (attacker.kind !== 'self') this.swing(attacker, dir, now);
      if (kind === HitKind.Normal) landsAt = this.showBlow(attacker, from, to, dir, now);
    }
    if (!victim) return;
    victim.hurtAt = landsAt;
    if (victim.kind === 'self') this.write(victim, `-${amount}`, 'taken', landsAt);
    else if (attacker?.kind === 'self') {
      if (kind === HitKind.Skill) this.write(victim, `${amount}!`, 'strong', landsAt);
      else this.write(victim, `${amount}`, 'dealt', landsAt);
    }
  }

  /** 기본 공격을 그리고, 맞은 것으로 보일 때를 돌려준다. */
  private showBlow(attacker: Character, from: Pose, to: Pose, dir: number, now: number): number {
    const { x, y } = to;
    if (attacker.kind === 'monster') {
      this.effects.add('hit', now, { x, y });
      return now;
    }
    if (jobOf(attacker.job).range === 1) {
      this.effects.add('slash', now, { x, y, angle: angleOf(dir) });
      return now;
    }
    const landsAt = now + SPARK_MS;
    this.effects.add('spark', now, { x: from.x, y: from.y, dx: x - from.x, dy: y - from.y }, SPARK_MS);
    this.effects.add('hit', landsAt, { x, y });
    return landsAt;
  }

  private showSkill({ src, skill: id, x, y }: ServerMsgOf<'SkillFx'>, now: number): void {
    const skill = SKILLS.get(id);
    if (!skill) return;
    const caster = this.find(src);
    const from = caster && this.poseOf(caster, now);
    const dir = from ? facing(x - from.x, y - from.y, from.dir) : 0;
    if (caster && caster.kind !== 'self') this.swing(caster, dir, now);
    const { effects } = this;
    switch (skill.key) {
      case 'heavy_strike':
        effects.add('slash', now, { x, y, angle: angleOf(dir) + Math.PI / 4 });
        effects.add('slash', now + 70, { x, y, angle: angleOf(dir) - Math.PI / 4 });
        effects.add('hit', now + 70, { x, y });
        break;
      case 'whirl':
        for (let turn = 0; turn < 4; turn++) {
          const angle = angleOf(dir) + (turn * Math.PI) / 2;
          const [dx, dy] = [-Math.cos(angle), -Math.sin(angle)];
          effects.add('slash', now + turn * 50, { x: x + dx * 0.7, y: y + dy * 0.7, angle });
        }
        break;
      case 'fireball':
        effects.add('fire', now, { x, y });
        break;
      case 'frost_field':
        effects.add('ice', now, { x, y }, skill.duration_ms);
        break;
      case 'healing_breeze':
        if (!caster) break;
        this.healers.add(caster);
        effects.add('heal', now, { owner: caster });
        break;
    }
  }

  private write(over: Character | null, text: string, tone: NumberTone, now: number): void {
    if (!over) return;
    const { x, y } = this.poseOf(over, now);
    this.effects.write(text, tone, x, y, now);
  }
}

function fighter(id: number, name: string, hpPct: number): Fighter {
  return {
    id, name, hpPct, dead: false, attackAt: -Infinity, attackDir: 0, hurtAt: -Infinity, frozenUntil: 0,
    guardUntil: 0,
  };
}
