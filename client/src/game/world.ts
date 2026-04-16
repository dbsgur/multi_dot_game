import {
  BossState,
  type ServerFrame,
  type ServerMsg,
  type ServerMsgOf,
  PlayerFlag,
  Slot,
  StatusKind,
} from '../net/protocol';
import { BattleShow } from './battle-show';
import { BOSS, MONSTERS, type MonsterKind } from './data';
import { Effects } from './effects';
import { type Focus, NO_FOCUS } from './focus';
import type { WorldMap } from './map';
import { type Pose, STEP_MS, TICK_MS } from './motion';
import { Predictor } from './predictor';
import { gainsOf } from './prize';
import { type Boons, NO_BOONS, mostFocused, rebirthsOf, stepMsOf } from './rebirth';
import { type Gait, RemoteMotion, walkingGait } from './remote-motion';
import { Statuses, describeStatus } from './status';
import { TickClock } from './tick-clock';

/** 쓰러진 몬스터가 사라지는 데 걸리는 시간. */
export const FALL_MS = 400;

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
  readonly statuses: Statuses;
}

export interface Self extends Fighter {
  kind: 'self';
  /** 손에 든 무기의 item id. */
  weapon: number;
  /** 그 무기의 강화 수치. */
  weaponPlus: number;
  /** 낀 갑옷과 장신구의 item id. 없으면 0. 무기와 함께 몸의 그림을 정한다. */
  armor: number;
  accessory: number;
  /** 고른 모습. `look.ts`의 `unpackLook`으로 푼다. 무기를 바꿔도 그대로다. */
  look: number;
  admin: boolean;
  /** 환생한 횟수. */
  rebirths: number;
}

export interface Player extends Fighter {
  kind: 'player';
  weapon: number;
  weaponPlus: number;
  armor: number;
  accessory: number;
  look: number;
  level: number;
  admin: boolean;
  rebirths: number;
  motion: RemoteMotion;
}

export interface Monster extends Fighter {
  kind: 'monster';
  /** 어떤 몬스터인지. */
  race: MonsterKind;
  motion: RemoteMotion;
  /** 느려지지 않았을 때 한 칸 가는 틱. */
  moveTicks: number;
  /** 자기 자리로 돌아가느라 때릴 수 없다고 서버가 답했다. */
  evadingUntil: number;
}

export type Entity = Player | Monster;
export type Person = Self | Player;
export type Character = Self | Entity;
export type Stats = ServerMsgOf<'Stats'>;
export type ItemStack = ServerMsgOf<'Inventory'>['items'][number];

export interface Death {
  at: number;
  /** 잃은 경험치. 바로 뒤에 오는 `Stats`를 받기 전에는 null. */
  lostExp: number | null;
}

export interface Cooldown {
  start: number;
  ms: number;
}

/** 보스가 없으면 `id`는 0이다. */
export interface Boss {
  id: number;
  x: number;
  y: number;
  hp: number;
  maxHp: number;
  /** 없으면 나타날 때, 나와 있으면 떠날 때. */
  changesAt: number;
}

/** 보스가 곧 내려칠 자리. */
export interface Slam {
  x: number;
  y: number;
  radius: number;
  start: number;
  end: number;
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
  /** 가진 장비 전부. 낀 것도 들어 있다. */
  inventory: readonly ItemStack[] = [];
  focus: Focus = NO_FOCUS;
  /** 환생하며 고른 은혜. */
  boons: Boons = NO_BOONS;
  /** 가 본 안전지대의 비트(`hasVisited`). 접속해서 아직 받지 못했으면 null. */
  visited: number | null = null;
  /** 차단한 사람들의 이름. */
  blocked: readonly string[] = [];
  /** 마지막으로 시작된 재사용 대기. 열쇠는 스킬 id나 `CooldownKey`. */
  readonly cooldowns = new Map<number, Cooldown>();
  boss: Boss | null = null;
  /** 보스와 함께 싸운 점수. 이번 보스에서 아직 얻지 않았으면 null. */
  bossPoints: { points: number; need: number } | null = null;
  slams: readonly Slam[] = [];
  readonly effects = new Effects<Character>();
  private readonly show = new BattleShow(this);
  private readonly clock = new TickClock();
  /** 죽기 직전까지 쌓은 경험치. */
  private expAtDeath = 0;
  /** 이번 프레임에 얻은 것을 모두 더한 것. */
  private gained = { exp: 0, gold: 0, help: false };
  /** 이번 프레임에 쓰러진 몬스터 가운데 마지막 것이 쓰러져 보이는 때. */
  private fellAt = 0;

  constructor(readonly map: WorldMap) {
    this.me = new Predictor((x, y) => map.isWalkable(x, y));
  }

  apply({ tick, msgs }: ServerFrame, now: number): void {
    this.show.begin(msgs);
    this.effects.prune(now);
    this.gained = { exp: 0, gold: 0, help: false };
    this.fellAt = now;
    for (const msg of msgs) this.applyMsg(tick, msg, now);
    this.showGains();
  }

  poseOf(character: Character, now: number): Pose {
    return character.kind === 'self' ? this.me.pose(now) : character.motion.sample(now);
  }

  /** 서버가 알고 있는 칸. */
  placeOf(character: Character): { x: number; y: number } {
    return character.kind === 'self' ? this.me : character.motion;
  }

  /** 나와 있는 보스에게 쌓은 점수가 있는지. */
  get isFightingBoss(): boolean {
    const { boss, bossPoints } = this;
    return boss !== null && boss.id !== 0 && bossPoints !== null && bossPoints.points > 0;
  }

  /** 낀 장비. 비어 있으면 undefined. */
  worn(slot: number): ItemStack | undefined {
    return this.inventory.find((stack) => stack.slot === slot);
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
          weapon: 0,
          weaponPlus: 0,
          armor: 0,
          accessory: 0,
          look: msg.look,
          admin: msg.admin,
          rebirths: 0,
          ...fighter(msg.self_id, msg.name, 100),
        };
        this.me.spawn(msg.x, msg.y, msg.dir);
        this.me.stepMs = STEP_MS;
        this.stats = null;
        this.death = null;
        this.entities.clear();
        this.fallen = [];
        this.inventory = [];
        this.focus = NO_FOCUS;
        this.boons = NO_BOONS;
        this.visited = null;
        this.blocked = [];
        this.cooldowns.clear();
        this.boss = null;
        this.bossPoints = null;
        this.slams = [];
        this.effects.clear();
        break;
      case 'EnterPlayer':
        if (msg.id === this.self?.id) break;
        this.entities.set(msg.id, {
          kind: 'player',
          weapon: msg.weapon,
          weaponPlus: msg.weapon_plus,
          armor: msg.armor,
          accessory: msg.accessory,
          look: msg.look,
          level: msg.level,
          admin: (msg.flags & PlayerFlag.Admin) !== 0,
          rebirths: msg.rebirths,
          motion: new RemoteMotion(tick, msg.x, msg.y, msg.dir, walkingGait(msg.step_ms)),
          ...fighter(msg.id, msg.name, msg.hp_pct),
          dead: (msg.flags & PlayerFlag.Dead) !== 0,
        });
        break;
      case 'EnterMonster': {
        const monster = MONSTERS.get(msg.kind);
        if (!monster) break;
        this.entities.set(msg.id, {
          kind: 'monster',
          race: monster,
          moveTicks: monster.move_ticks,
          evadingUntil: 0,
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
          const entity = this.entities.get(id);
          if (entity?.kind === 'monster') entity.motion.pace(gaitOf(entity, now));
          entity?.motion.push(tick, x, y, dir, at, now);
        }
        break;
      }
      case 'Teleport':
        this.teleport(tick, msg, now);
        break;
      case 'StepAck':
        this.me.ack(msg.seq, msg.x, msg.y, msg.ok, now);
        break;
      case 'SkillFx':
        this.show.skill(msg, now);
        break;
      case 'Hit': {
        const victim = this.find(msg.dst);
        if (victim) victim.hpPct = msg.hp_pct;
        this.show.hit(msg, now);
        break;
      }
      case 'Status':
        this.setStatus(msg, now);
        break;
      case 'Weapon': {
        const character = this.find(msg.id);
        if (character && character.kind !== 'monster') {
          character.weapon = msg.item;
          character.weaponPlus = msg.plus;
        }
        break;
      }
      case 'Look': {
        const character = this.find(msg.id);
        if (character && character.kind !== 'monster') character.look = msg.look;
        break;
      }
      case 'Gear': {
        // 내 것은 가방에서 읽는다. 가방이 늘 함께 오고 더 자세하다.
        const character = this.find(msg.id);
        if (character?.kind === 'player') {
          character.armor = msg.armor;
          character.accessory = msg.accessory;
        }
        break;
      }
      case 'Inventory': {
        this.inventory = msg.items;
        const held = this.worn(Slot.Main);
        if (this.self && held) {
          this.self.weapon = held.item;
          this.self.weaponPlus = held.plus;
        }
        if (this.self) {
          this.self.armor = this.worn(Slot.Armor)?.item ?? 0;
          this.self.accessory = this.worn(Slot.Accessory)?.item ?? 0;
        }
        break;
      }
      case 'Focus':
        this.focus = { counts: msg.counts, band: msg.band, most: mostFocused(this.boons) };
        break;
      case 'Boons':
        this.boons = msg;
        // 접속할 때는 `Focus`가 먼저 온다.
        this.focus = { ...this.focus, most: mostFocused(msg) };
        this.me.stepMs = stepMsOf(msg);
        if (this.self) this.self.rebirths = rebirthsOf(msg);
        break;
      case 'Reborn':
        this.reborn(msg, now);
        break;
      case 'Blocked':
        this.blocked = msg.names;
        break;
      case 'Visited':
        this.visited = msg.zones;
        break;
      case 'Cooldown':
        this.cooldowns.set(msg.skill, { start: now, ms: msg.ms });
        break;
      case 'Boss':
        this.setBoss(msg, now);
        break;
      case 'BossPoints':
        this.bossPoints = { points: msg.points, need: msg.need };
        break;
      case 'Slam':
        this.warnSlam(msg, now);
        break;
      case 'Death':
        this.die(msg.id, now);
        break;
      case 'Reward': {
        // 같은 틱에 쓰러지면서 얻은 경험치는 잃은 양에서 빠지지 않게 한다.
        this.expAtDeath += msg.exp;
        const { exp, gold, help } = this.gained;
        this.gained = { exp: exp + msg.exp, gold: gold + msg.gold, help: help || msg.help };
        break;
      }
      case 'LevelUp': {
        const character = this.find(msg.id);
        if (!character) break;
        if (character.kind === 'player') character.level = msg.level;
        this.effects.add('levelup', now, { owner: character });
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

  /** 한꺼번에 여럿을 잡아도 얻은 것은 마지막 하나가 쓰러질 때 한 줄로 띄운다. */
  private showGains(): void {
    const gains = [...gainsOf(this.gained), ...(this.gained.help ? ['도움'] : [])];
    if (this.self && gains.length > 0) this.show.write(this.self, gains.join(' '), 'gained', this.fellAt);
  }

  private reborn({ id, rebirths, step_ms }: ServerMsgOf<'Reborn'>, now: number): void {
    const character = this.find(id);
    if (!character || character.kind === 'monster') return;
    character.rebirths = rebirths;
    // 내 레벨과 걸음은 뒤따라오는 `Stats`와 `Boons`로 안다.
    if (character.kind === 'player') {
      character.level = 1;
      character.motion.pace(walkingGait(step_ms));
    }
    for (const kind of ['levelup', 'revive'] as const) this.effects.add(kind, now, { owner: character });
  }

  private teleport(tick: number, { id, x, y }: ServerMsgOf<'Teleport'>, now: number): void {
    const character = this.find(id);
    if (!character) return;
    const dash = character.dead ? null : this.show.dash(character, { x, y }, now);
    if (character.kind === 'self') {
      if (dash) {
        this.me.slide(x, y, dash.ms, now);
        // 서버는 뛰어든 자리에서 대상을 보는데, 내 방향은 따로 알려 주지 않는다. 이동 스킬은 보던 쪽 그대로다.
        if (dash.dir !== null) this.me.dir = dash.dir;
      } else this.me.teleport(x, y);
      this.death = null;
    } else if (dash) character.motion.slide(tick, x, y, dash.ms, now);
    else character.motion.teleport(tick, x, y);
    if (!character.dead) return;
    character.dead = false;
    character.hpPct = 100;
    this.effects.add('revive', now, { x, y });
  }

  private setStatus({ id, status, value, ms, src }: ServerMsgOf<'Status'>, now: number): void {
    const target = this.find(id);
    const info = describeStatus(status);
    if (!target || !info) return;
    const by = src === id ? undefined : this.find(src);
    target.statuses.set(status, value, ms, by && by.kind !== 'self' ? by.name : null, now);
    if (target.kind === 'monster' && status === StatusKind.slow) target.motion.pace(gaitOf(target, now));
    if (ms > 0) this.show.status(target, this.find(src), info.good, now);
  }

  private setBoss({ state, next_in, id, x, y, hp, max_hp }: ServerMsgOf<'Boss'>, now: number): void {
    const changesAt = now + next_in * 1000;
    if (state === BossState.Alive) {
      this.boss = { id, x, y, hp, maxHp: max_hp, changesAt };
      return;
    }
    this.bossPoints = null;
    this.cancelSlams(now);
    const { x: altarX, y: altarY } = BOSS;
    this.boss = { id: 0, x: altarX, y: altarY, hp: 0, maxHp: 0, changesAt };
  }

  private warnSlam({ x, y, radius, ms }: ServerMsgOf<'Slam'>, now: number): void {
    const slam = { x, y, radius, start: now, end: now + ms };
    this.slams = [...this.slams.filter(({ end }) => end > now), slam];
    // 범위에 맞는 크기의 그림을 쓴다.
    this.effects.add(radius >= 3 ? 'slam' : 'quake', slam.end, { x, y });
  }

  private die(id: number, now: number): void {
    const character = this.find(id);
    if (!character) return;
    character.dead = true;
    character.hpPct = 0;
    character.statuses.clear();
    if (character.kind === 'self') {
      this.death = { at: now, lostExp: null };
      this.expAtDeath = this.stats?.exp ?? 0;
    } else if (character.kind === 'monster') {
      this.entities.delete(id);
      // 사라졌다는 소식은 다음 틱에 온다.
      if (character.race.id === BOSS.id) this.cancelSlams(now);
      this.fallen = this.fallen.filter(({ at }) => now - at < FALL_MS);
      // 날아가던 불티가 닿은 뒤에 쓰러진다.
      const at = Math.max(now, character.hurtAt);
      this.fallen.push({ monster: character, at });
      this.fellAt = Math.max(this.fellAt, at);
    }
  }

  /** 보스가 없어지면 예고한 내려치기도 일어나지 않는다. */
  private cancelSlams(now: number): void {
    this.slams = [];
    this.effects.cancel('slam', now);
    this.effects.cancel('quake', now);
  }
}

function fighter(id: number, name: string, hpPct: number): Fighter {
  return {
    id, name, hpPct, dead: false, attackAt: -Infinity, attackDir: 0, hurtAt: -Infinity,
    statuses: new Statuses(),
  };
}

/** 느려진 만큼 늘어난 걸음. 몬스터는 서버가 정확한 간격으로 움직인다. */
function gaitOf({ moveTicks, statuses }: Monster, now: number): Gait {
  const slow = statuses.valueOf('slow', now) ?? 0;
  return { stepMs: Math.ceil(moveTicks / (1 - slow / 100)) * TICK_MS, slackMs: 0 };
}
