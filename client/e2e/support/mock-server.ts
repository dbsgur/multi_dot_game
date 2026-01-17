import type { Page, WebSocketRoute } from '@playwright/test';
import monsterData from '../../../shared/data/monsters.json' with { type: 'json' };
import { type Skill, jobOf, skillsOf } from '../../src/game/data';
import { DELTA } from '../../src/game/motion';
import { distance } from '../../src/game/targeting';
import { isInTown } from '../../src/game/zones';
import {
  Channel,
  HitKind,
  PROTOCOL_VERSION,
  PlayerFlag,
  RejectCode,
  StatusKind,
  type ClientMsg,
  type ServerMsg,
  decodeClient,
  encodeFrame,
} from '../../src/net/protocol';
import { map } from './walker';

const MONSTERS = new Map(monsterData.monsters.map((monster) => [monster.id, monster]));
const REVIVE_TICKS = 30;
const TOWN = { x: 128, y: 128 };

interface Member {
  id: number;
  name: string;
  job: number;
  level: number;
  exp: number;
  hp: number;
  mp: number;
  /** 살아나는 틱. 살아 있으면 null. */
  revivesAt: number | null;
  x: number;
  y: number;
  dir: number;
  steps: { seq: number; dir: number }[];
  readyAt: number;
  outbox: ServerMsg[];
  socket: WebSocketRoute | null;
}

interface Foe {
  id: number;
  kind: number;
  x: number;
  y: number;
  hp: number;
  /** 반격할 상대. */
  anger: Member | null;
}

/**
 * 화면만 시험할 때 쓰는 가짜 서버. 모두가 서로를 보고, 걷기와 대화와 싸움을 흉내 낸다.
 * 몬스터는 제자리에서 반격만 하고, 재사용 대기는 알리기만 할 뿐 지키는지 보지 않는다.
 */
export class MockServer {
  readonly received: ClientMsg[] = [];
  /** 끊긴 상황을 만들 때 켠다. */
  down = false;
  private readonly members = new Map<number, Member>();
  private readonly foes = new Map<number, Foe>();
  private readonly accounts = new Map<string, { name: string; job: number }>();
  private nextId = 1;
  private tick = 1000;
  private readonly timer = setInterval(() => this.update(), 100);

  constructor(readonly spawn = { ...TOWN }) {}

  async attach(page: Page): Promise<void> {
    const headers = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*' };
    await page.route('**/api/info', (route) =>
      this.down
        ? route.abort()
        : route.fulfill({
            headers,
            json: {
              protocol: PROTOCOL_VERSION,
              map_hash: map.hash,
              online: this.members.size,
              signups_open: true,
              wt: null,
            },
          }),
    );
    await page.route('**/api/guest', (route) => {
      const { nickname, job } = route.request().postDataJSON() as { nickname: string; job: number };
      if (nickname === '운영자') {
        const json = { error: 'bad_nickname', message: '쓸 수 없는 닉네임입니다.' };
        return route.fulfill({ status: 400, headers, json });
      }
      const token = `token-${this.accounts.size}`;
      this.accounts.set(token, { name: nickname, job });
      return route.fulfill({ headers, json: { token, name: nickname } });
    });
    await page.routeWebSocket(/\/ws$/, (socket) => {
      if (this.down) return void socket.close();
      let member: Member | null = null;
      socket.onMessage((data) => {
        const msg = decodeClient(data as Buffer);
        this.received.push(msg);
        if (msg.type === 'Hello') {
          const account = this.accounts.get(msg.token);
          if (account) member = this.join(account, socket);
          else this.kick(socket, 1, '');
        } else if (member) this.handle(member, msg);
      });
      socket.onClose(() => {
        if (member) this.leave(member.id);
      });
    });
  }

  /** 스스로 걸어 다니는 사람을 넣는다. */
  addBots(count: number): void {
    for (let i = 0; i < count; i++) this.join({ name: `손님${i + 1}`, job: i % 2 }, null);
  }

  addMonster(kind: number, x: number, y: number): number {
    const foe = { id: this.nextId++, kind, x, y, hp: MONSTERS.get(kind)!.hp, anger: null };
    this.foes.set(foe.id, foe);
    this.broadcast(enterMonster(foe));
    return foe.id;
  }

  /** 접속한 사람의 상태를 바로 바꾼다. */
  setMember(name: string, change: Partial<Pick<Member, 'level' | 'exp' | 'hp' | 'mp'>>): void {
    const member = this.named(name);
    member.outbox.push(statsOf(Object.assign(member, change)));
  }

  /** 걷지 않고 자리를 옮긴다. */
  warp(name: string, x: number, y: number): void {
    const member = this.named(name);
    Object.assign(member, { x, y, steps: [] });
    this.broadcast({ type: 'Teleport', id: member.id, x, y });
  }

  broadcast(msg: ServerMsg): void {
    for (const member of this.members.values()) member.outbox.push(msg);
  }

  kickAll(reason: number, text: string): void {
    for (const { socket } of this.members.values()) if (socket) this.kick(socket, reason, text);
  }

  dropAll(): void {
    for (const { id, socket } of [...this.members.values()]) {
      if (!socket) continue;
      this.leave(id);
      void socket.close();
    }
  }

  stop(): void {
    clearInterval(this.timer);
  }

  private named(name: string): Member {
    return [...this.members.values()].find((member) => member.name === name)!;
  }

  private kick(socket: WebSocketRoute, reason: number, text: string): void {
    this.push(socket, [{ type: 'Kick', reason, text }]);
    void socket.close();
  }

  private push(socket: WebSocketRoute, msgs: ServerMsg[]): void {
    socket.send(Buffer.from(encodeFrame({ tick: this.tick, msgs })));
  }

  private join(account: { name: string; job: number }, socket: WebSocketRoute | null): Member {
    const id = this.nextId++;
    const spread = socket ? 0 : 1;
    const member: Member = {
      id,
      ...account,
      level: 1,
      exp: 0,
      ...fullOf(account.job, 1),
      revivesAt: null,
      x: this.spawn.x + spread * (((id * 7) % 25) - 12),
      y: this.spawn.y + spread * (((id * 5) % 15) - 7),
      dir: 0,
      steps: [],
      readyAt: 0,
      outbox: [],
      socket,
    };
    const { x, y, dir, name, job } = member;
    member.outbox.push({
      type: 'Welcome', version: PROTOCOL_VERSION, self_id: id, map_hash: map.hash, x, y, dir, job,
      guest: true, admin: false, name,
    }, statsOf(member));
    for (const foe of this.foes.values()) member.outbox.push(enterMonster(foe));
    for (const other of this.members.values()) {
      member.outbox.push(enter(other));
      other.outbox.push(enter(member));
    }
    this.members.set(id, member);
    return member;
  }

  private leave(id: number): void {
    this.members.delete(id);
    this.broadcast({ type: 'Leave', ids: [id] });
  }

  private handle(member: Member, msg: ClientMsg): void {
    const { revivesAt, x, y } = member;
    if (msg.type === 'Step') {
      if (revivesAt === null) member.steps.push(msg);
      else member.outbox.push({ type: 'StepAck', seq: msg.seq, x, y, ok: false });
    } else if (msg.type === 'Ping') member.outbox.push({ type: 'Pong', t: msg.t });
    else if (msg.type === 'Chat') {
      const { id, name } = member;
      this.broadcast({ type: 'Chat', channel: Channel.Say, id, name, text: msg.text });
    } else if (revivesAt === null && msg.type === 'Attack') {
      const { range } = jobOf(member.job);
      const foe = this.aim(member, msg.target, range);
      if (foe) this.settle(member, [this.strike(member, foe, 1, HitKind.Normal)]);
    } else if (revivesAt === null && msg.type === 'Skill') {
      this.cast(member, skillsOf(member.job)[msg.slot]!, msg.target);
    }
  }

  private cast(member: Member, skill: Skill, target: number): void {
    const { id: src, outbox } = member;
    if (member.level < skill.level) {
      outbox.push({ type: 'Reject', code: RejectCode.SkillLocked });
      return;
    }
    const aimed = skill.target === 'enemy' ? this.aim(member, target, skill.range) : member;
    if (!aimed) return;
    member.mp -= skill.mp;
    outbox.push({ type: 'Cooldown', slot: skill.slot, ms: skill.cooldown_ms });
    const { x, y } = aimed;
    this.broadcast({ type: 'SkillFx', src, skill: skill.id, x, y });
    if (skill.heal) {
      const { hp } = fullOf(member.job, member.level);
      const amount = Math.floor(hp * skill.heal);
      member.hp = Math.min(hp, member.hp + amount);
      const hp_pct = Math.ceil((member.hp / hp) * 100);
      this.broadcast({ type: 'Hit', src, dst: src, amount, kind: HitKind.Heal, hp_pct });
    }
    const near = [...this.foes.values()].filter((foe) => distance(foe, aimed) <= skill.radius);
    const struck = skill.power > 0 ? near : [];
    const hits = struck.map((foe) => this.strike(member, foe, skill.power, HitKind.Skill));
    if (skill.duration_ms) {
      const status = skill.power > 0 ? StatusKind.Frozen : StatusKind.Guard;
      const ids = skill.power > 0 ? struck.map(({ id }) => id) : [src];
      for (const id of ids) this.broadcast({ type: 'Status', id, status, ms: skill.duration_ms });
    }
    this.settle(member, hits);
  }

  private aim(member: Member, target: number, range: number): Foe | null {
    const foe = this.foes.get(target);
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

  private strike(member: Member, foe: Foe, power: number, kind: number): Foe {
    const { hp, def } = MONSTERS.get(foe.kind)!;
    const [base, perLevel] = jobOf(member.job).atk as [number, number];
    const amount = Math.max(1, Math.floor((base + perLevel * member.level) * power) - def);
    foe.hp = Math.max(0, foe.hp - amount);
    foe.anger = member;
    const hp_pct = Math.ceil((foe.hp / hp) * 100);
    this.broadcast({ type: 'Hit', src: member.id, dst: foe.id, amount, kind, hp_pct });
    return foe;
  }

  /** 맞은 몬스터 가운데 죽은 것과, 그래서 얻은 것을 알린다. */
  private settle(member: Member, hits: Foe[]): void {
    const before = member.level;
    const dead = hits.filter(({ hp }) => hp === 0);
    for (const { id } of dead) {
      this.foes.delete(id);
      this.broadcast({ type: 'Death', id });
    }
    for (const { kind } of dead) {
      const exp = 5 + 3 * MONSTERS.get(kind)!.level;
      member.exp += exp;
      member.outbox.push({ type: 'Reward', exp, gold: 0 });
    }
    while (member.exp >= needOf(member.level)) {
      member.exp -= needOf(member.level);
      member.level += 1;
    }
    if (member.level > before) {
      Object.assign(member, fullOf(member.job, member.level));
      this.broadcast({ type: 'LevelUp', id: member.id, level: member.level });
    }
    member.outbox.push(statsOf(member));
  }

  private strikeBack(foe: Foe, member: Member): void {
    const { atk } = MONSTERS.get(foe.kind)!;
    member.hp = Math.max(0, member.hp - atk);
    const { hp } = fullOf(member.job, member.level);
    const hp_pct = Math.ceil((member.hp / hp) * 100);
    const { id } = member;
    this.broadcast({ type: 'Hit', src: foe.id, dst: id, amount: atk, kind: HitKind.Normal, hp_pct });
    if (member.hp === 0) {
      foe.anger = null;
      member.revivesAt = this.tick + REVIVE_TICKS;
      member.steps = [];
      member.exp -= Math.floor(member.exp / 20);
      this.broadcast({ type: 'Death', id });
    }
    member.outbox.push(statsOf(member));
  }

  private revive(member: Member): void {
    member.revivesAt = null;
    Object.assign(member, fullOf(member.job, member.level));
    this.warp(member.name, TOWN.x, TOWN.y);
    member.outbox.push(statsOf(member));
  }

  private update(): void {
    this.tick += 1;
    for (const foe of this.foes.values()) {
      const { anger } = foe;
      if (!anger || (this.tick + foe.id) % MONSTERS.get(foe.kind)!.attack_ticks !== 0) continue;
      if (distance(foe, anger) <= 1) this.strikeBack(foe, anger);
    }
    for (const member of this.members.values()) {
      if (member.revivesAt !== null && this.tick >= member.revivesAt) this.revive(member);
    }
    const moved: Member[] = [];
    for (const member of this.members.values()) {
      if (!member.socket && this.tick % 3 === member.id % 3) {
        const turn = Math.random() < 0.2;
        member.steps.push({ seq: 0, dir: turn ? Math.floor(Math.random() * 4) : member.dir });
      }
      if (this.tick < member.readyAt) continue;
      const step = member.steps.shift();
      if (!step) continue;
      member.dir = step.dir;
      const [dx, dy] = DELTA[step.dir]!;
      const ok = map.isWalkable(member.x + dx, member.y + dy);
      if (ok) {
        member.x += dx;
        member.y += dy;
        member.readyAt = this.tick + 3;
      } else if (!member.socket) member.dir = Math.floor(Math.random() * 4);
      member.outbox.push({ type: 'StepAck', seq: step.seq, x: member.x, y: member.y, ok });
      moved.push(member);
    }
    for (const member of this.members.values()) {
      const moves = moved
        .filter(({ id }) => id !== member.id)
        .map(({ id, x, y, dir }) => ({ id, x, y, dir }));
      if (moves.length > 0) member.outbox.push({ type: 'Moves', moves });
      const msgs = member.outbox.splice(0);
      if (member.socket && msgs.length > 0) this.push(member.socket, msgs);
    }
  }
}

function enter({ id, x, y, dir, job, name, level, hp, revivesAt }: Member): ServerMsg {
  return {
    type: 'EnterPlayer', id, x, y, dir, job, level, weapon: 0, name,
    hp_pct: Math.ceil((hp / fullOf(job, level).hp) * 100),
    flags: revivesAt === null ? 0 : PlayerFlag.Dead,
  };
}

function enterMonster({ id, kind, x, y, hp }: Foe): ServerMsg {
  const hp_pct = Math.ceil((hp / MONSTERS.get(kind)!.hp) * 100);
  return { type: 'EnterMonster', id, kind, x, y, dir: 2, hp_pct };
}

function needOf(level: number): number {
  return 20 * level ** 2;
}

function fullOf(job: number, level: number): { hp: number; mp: number } {
  const [hp, hpPerLevel] = jobOf(job).hp as [number, number];
  const [mp, mpPerLevel] = jobOf(job).mp as [number, number];
  return { hp: hp + hpPerLevel * level, mp: mp + mpPerLevel * level };
}

function statsOf({ job, level, exp, hp, mp }: Member): ServerMsg {
  const full = fullOf(job, level);
  return {
    type: 'Stats', level, exp, exp_need: needOf(level), hp, max_hp: full.hp, mp, max_mp: full.mp,
    atk: 0, def: 0, gold: 0, hp_potion: 0, mp_potion: 0,
  };
}
