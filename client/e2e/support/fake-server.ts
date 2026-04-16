import type { Page, WebSocketRoute } from '@playwright/test';
import { BOSS, WEAPONS } from '../../src/game/data';
import { isValidLook } from '../../src/game/look';
import { DELTA } from '../../src/game/motion';
import { type Boons, NO_BOONS, stepMsOf } from '../../src/game/rebirth';
import { TOWN_CENTER, centerOf, homeOf } from '../../src/game/zones';
import {
  BossState,
  Channel,
  type ClientMsg,
  FocusBand,
  KickReason,
  PROTOCOL_VERSION,
  RejectCode,
  type ServerMsg,
  Slot,
  decodeClient,
  encodeFrame,
} from '../../src/net/protocol';
import { type Account, FakeApi } from './fake-api';
import { addItem, handleBag, sendBag } from './fake-bag';
import { REST, advance, afflict, attack, cast } from './fake-battle';
import { rebirth } from './fake-rebirth';
import {
  type Foe,
  type Member,
  type Room,
  boonsOf,
  enterMonster,
  enterPlayer,
  fullOf,
  gearMsg,
  healthOf,
  statsOf, weaponMsg,
} from './fake-state';
import { moveTo, travel, visit } from './fake-travel';
import { map } from './walker';

const TICK_MS = 100;
/** 늦게 온 걸음을 이만큼까지 몰아서 걷게 해 준다. */
const STEP_GRACE_MS = 300;
/** 모습을 바꾼 뒤 다시 바꿀 수 있을 때까지의 틱. */
const LOOK_REST = 1000 / TICK_MS;

/** 접속한 사람에게 바로 줄 수 있는 것. */
type Change = Partial<
  Pick<
    Member,
    'level' | 'exp' | 'hp' | 'mp' | 'gold' | 'hpPotion' | 'mpPotion' | 'focus' | 'visited' | 'admin' | 'look'
  >
> & {
  /** 적지 않은 은혜는 없는 것이 된다. */
  boons?: Partial<Boons>;
};

/**
 * 화면만 시험할 때 쓰는 가짜 서버. 모두가 서로를 보고, 걷기, 대화, 싸움, 가방을 흉내 낸다.
 * 몬스터는 제자리에서 반격만 하고, 판정은 화면을 시험할 만큼만 맞다. 진짜 규칙은 `crates/world`에 있다.
 */
export class FakeServer implements Room {
  readonly received: ClientMsg[] = [];
  /** 다음에 가방에서 한 일의 답보다 먼저 보낼 것. */
  readonly early: ServerMsg[] = [];
  readonly members = new Map<number, Member>();
  readonly foes = new Map<number, Foe>();
  readonly api = new FakeApi(
    () => this.members.size,
    (name) => this.withdraw(name),
  );
  tick = 1000;
  /** 새로 접속한 사람에게 보내는 보스 상태. */
  private boss: ServerMsg = waiting(1500);
  private bossLeavesAt = 0;
  /** 끊겼다가 다시 접속하면 이어지는 캐릭터. */
  private readonly saved = new Map<Account, Member>();
  private nextId = 1;
  private readonly timer = setInterval(() => this.update(), TICK_MS);

  /** `newcomer`는 새 캐릭터가 처음부터 갖는 것. */
  constructor(
    readonly spawn = { ...TOWN_CENTER },
    readonly newcomer: Change = {},
  ) {}

  /** 끊긴 상황을 만들 때 켠다. */
  get down(): boolean {
    return this.api.down;
  }

  set down(value: boolean) {
    this.api.down = value;
  }

  async attach(page: Page): Promise<void> {
    await this.api.attach(page);
    await page.routeWebSocket(/\/ws$/, (socket) => {
      if (this.down) return void socket.close();
      let member: Member | null = null;
      socket.onMessage((data) => {
        const msg = decodeClient(data as Buffer);
        this.received.push(msg);
        if (msg.type === 'Hello') {
          const account = this.api.find(msg.token);
          if (account) member = this.enter(account, socket);
          else this.kick(socket, KickReason.BadToken, '');
        } else if (member) this.handle(member, msg);
      });
      socket.onClose(() => {
        if (member?.socket === socket) this.leave(member.id);
      });
    });
  }

  /** 스스로 걸어 다니는 사람을 넣는다. */
  addBots(count: number): void {
    for (let i = 0; i < count; i++) {
      const bot = create(`손님${i + 1}`, 1 + (i % WEAPONS.length));
      const spread = { x: ((this.nextId * 7) % 25) - 12, y: ((this.nextId * 5) % 15) - 7 };
      Object.assign(bot, { x: this.spawn.x + spread.x, y: this.spawn.y + spread.y, wanders: true });
      this.place(bot);
    }
  }

  /** 가만히 서 있는 사람. `actAs`로 움직인다. */
  addPlayer(name: string, weapon: number, x: number, y: number, change: Change = {}): number {
    const member = create(name, weapon, change);
    Object.assign(member, { x, y });
    this.place(member);
    return member.id;
  }

  addMonster(kind: number, x: number, y: number): number {
    const hp = healthOf(kind);
    const foe = { id: this.nextId++, kind, x, y, hp, maxHp: hp, anger: null, statuses: new Map() };
    this.foes.set(foe.id, foe);
    this.broadcast(enterMonster(foe));
    return foe.id;
  }

  /** 이 사람이 보낸 것처럼 처리한다. */
  actAs(name: string, msg: ClientMsg): void {
    this.handle(this.named(name), msg);
  }

  /** 접속한 사람의 상태를 바로 바꾼다. 레벨을 바꾸고 체력을 주지 않으면 가득 채운다. */
  setMember(name: string, { boons, ...change }: Change): void {
    const member = this.named(name);
    Object.assign(member, change);
    if (boons) member.boons = { ...NO_BOONS, ...boons };
    if (change.level !== undefined) Object.assign(member, { ...vitals(member), ...change });
    if (change.focus) member.outbox.push({ type: 'Focus', ...member.focus });
    if (boons) member.outbox.push(boonsOf(member));
    member.outbox.push(statsOf(member));
  }

  /** 장비를 주고 uid를 돌려준다. 칸을 정하면 끼고 있던 것은 가방으로 간다. */
  give(name: string, item: number, plus = 0, slot: number = Slot.Bag): number {
    const member = this.named(name);
    const worn = slot === Slot.Bag ? undefined : member.items.find((stack) => stack.slot === slot);
    if (worn) worn.slot = Slot.Bag;
    const uid = addItem(member, item, plus, slot);
    sendBag(member);
    if (slot === Slot.Bag) member.outbox.push({ type: 'Loot', uid, item });
    if (slot === Slot.Main) this.broadcast(weaponMsg(member));
    if (slot === Slot.Armor || slot === Slot.Accessory) this.broadcast(gearMsg(member));
    member.outbox.push(statsOf(member));
    return uid;
  }

  /** 화면이 모르게 장비를 없앤다. */
  take(name: string, item: number): void {
    const member = this.named(name);
    member.items = member.items.filter((stack) => stack.item !== item);
  }

  /** 효과를 건다. `value`는 0~1. */
  afflict(id: number, kind: string, value: number, ms: number, src = 0): void {
    const target = this.members.get(id) ?? this.foes.get(id);
    if (target) afflict(this, target, kind, value, ms, src);
  }

  /** 보스를 제단에 부른다. `seconds`는 떠날 때까지 남은 시간. */
  summonBoss(seconds = 600): number {
    const id = this.addMonster(BOSS.id, BOSS.x, BOSS.y);
    this.bossLeavesAt = this.tick + (seconds * 1000) / TICK_MS;
    this.tellBoss();
    return id;
  }

  /** 보스가 쓰러졌거나 떠났다. `msgs`는 그 틱에 이 사람이 함께 받는 것. */
  endBoss(id: number, name: string, ...msgs: ServerMsg[]): void {
    this.foes.delete(id);
    this.send(name, ...msgs);
    this.broadcast({ type: 'Leave', ids: [id] });
    this.waitForBoss(1500);
  }

  /** 보스가 없는 동안의 남은 시간. */
  waitForBoss(seconds: number): void {
    this.boss = waiting(seconds);
    this.broadcast(this.boss);
  }

  /** 걷지 않고 자리를 옮긴다. */
  warp(name: string, x: number, y: number): void {
    moveTo(this, this.named(name), { x, y });
  }

  idOf(name: string): number {
    return this.named(name).id;
  }

  send(name: string, ...msgs: ServerMsg[]): void {
    this.named(name).outbox.push(...msgs);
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
    const member = [...this.members.values()].find((one) => one.name === name);
    if (!member) throw new Error(`접속하지 않은 사람: ${name}`);
    return member;
  }

  private withdraw(name: string): void {
    const member = [...this.members.values()].find((one) => one.name === name);
    if (member?.socket) this.kick(member.socket, KickReason.Deleted, '탈퇴했습니다.');
  }

  private kick(socket: WebSocketRoute, reason: number, text: string): void {
    this.push(socket, [{ type: 'Kick', reason, text }]);
    void socket.close();
  }

  private push(socket: WebSocketRoute, msgs: ServerMsg[]): void {
    socket.send(Buffer.from(encodeFrame({ tick: this.tick, msgs })));
  }

  private enter(account: Account, socket: WebSocketRoute): Member {
    let member = this.saved.get(account);
    if (!member) {
      member = create(account.name, account.weapon, { look: account.look, ...this.newcomer });
      Object.assign(member, this.spawn);
      this.saved.set(account, member);
    }
    if (member.socket) {
      this.kick(member.socket, KickReason.Replaced, '다른 곳에서 접속했습니다.');
      this.leave(member.id);
    }
    Object.assign(member, { socket, steps: [], outbox: [], guest: account.id === null });
    member.id = this.nextId++;
    const { id, x, y, dir, name, guest, admin, look, focus, blocked } = member;
    member.outbox.push(
      {
        type: 'Welcome', version: PROTOCOL_VERSION, self_id: id, map_hash: map.hash, x, y, dir, guest,
        admin, look, name,
      },
      statsOf(member),
    );
    sendBag(member);
    member.outbox.push(
      { type: 'Focus', ...focus },
      boonsOf(member),
      { type: 'Blocked', names: blocked },
      { type: 'Visited', zones: member.visited },
    );
    for (const [skill, until] of member.cooldowns) {
      if (until > this.tick && skill !== REST) {
        member.outbox.push({ type: 'Cooldown', skill, ms: (until - this.tick) * TICK_MS });
      }
    }
    member.outbox.push(this.boss);
    this.place(member);
    return member;
  }

  private place(member: Member): void {
    member.id ||= this.nextId++;
    for (const foe of this.foes.values()) member.outbox.push(enterMonster(foe));
    for (const other of this.members.values()) {
      member.outbox.push(enterPlayer(other));
      other.outbox.push(enterPlayer(member));
    }
    this.members.set(member.id, member);
  }

  private leave(id: number): void {
    const member = this.members.get(id);
    if (member) member.socket = null;
    this.members.delete(id);
    this.broadcast({ type: 'Leave', ids: [id] });
  }

  private handle(member: Member, msg: ClientMsg): void {
    const { revivesAt, x, y } = member;
    if (msg.type === 'Ping') member.outbox.push({ type: 'Pong', t: msg.t });
    else if (msg.type === 'Chat') this.say(member, msg.text);
    else if (msg.type === 'Block') {
      const others = member.blocked.filter((name) => name !== msg.name);
      member.blocked = msg.on ? [...others, msg.name] : others;
      member.outbox.push({ type: 'Blocked', names: member.blocked });
    } else if (msg.type === 'Report') {
      const text = '신고를 접수했습니다.';
      member.outbox.push({ type: 'Chat', channel: Channel.System, id: 0, name: '', text });
    } else if (msg.type === 'Step') {
      if (revivesAt === null) member.steps.push(msg);
      else member.outbox.push({ type: 'StepAck', seq: msg.seq, x, y, ok: false });
    } else if (revivesAt !== null || msg.type === 'Hello') return;
    else if (msg.type === 'Look') this.wear(member, msg.look);
    else if (msg.type === 'Rebirth') rebirth(this, member, msg);
    else if (msg.type === 'Travel') travel(this, member, msg.zone);
    else if (msg.type === 'Attack') attack(this, member, msg.target);
    else if (msg.type === 'Skill') cast(this, member, msg.skill, msg.target);
    else {
      member.outbox.push(...this.early.splice(0));
      handleBag(this, member, msg);
    }
  }

  /** 겉모습을 바꾼다. 어디서나 되고, 같은 겉모습이거나 쓰러져 있으면 아무 답도 하지 않는다. */
  private wear(member: Member, look: number): void {
    const reject = (code: number) => member.outbox.push({ type: 'Reject', code });
    if (!isValidLook(look)) return void reject(RejectCode.NotFound);
    if (look === member.look) return;
    if (this.tick - member.lookedAt < LOOK_REST) return void reject(RejectCode.Cooldown);
    Object.assign(member, { look, lookedAt: this.tick });
    this.broadcast({ type: 'Look', id: member.id, look });
  }

  private say({ id, name }: Member, text: string): void {
    for (const other of this.members.values()) {
      if (other.blocked.includes(name)) continue;
      other.outbox.push({ type: 'Chat', channel: Channel.Say, id, name, text });
    }
  }

  private revive(member: Member): void {
    member.revivesAt = null;
    Object.assign(member, vitals(member));
    moveTo(this, member, centerOf(homeOf(member.x, member.y)));
    member.outbox.push(statsOf(member));
  }

  private tellBoss(): void {
    const alive = [...this.foes.values()].find(({ kind }) => kind === BOSS.id);
    if (!alive) {
      if (this.boss.type === 'Boss' && this.boss.state === BossState.Alive) this.waitForBoss(1800);
      return;
    }
    const { id, x, y, hp, maxHp } = alive;
    const next_in = Math.ceil(((this.bossLeavesAt - this.tick) * TICK_MS) / 1000);
    this.boss = { type: 'Boss', state: BossState.Alive, next_in, id, x, y, hp, max_hp: maxHp };
    this.broadcast(this.boss);
  }

  private update(): void {
    this.tick += 1;
    advance(this);
    if (this.tick % 10 === 0) this.tellBoss();
    for (const member of this.members.values()) {
      if (member.revivesAt !== null && this.tick >= member.revivesAt) this.revive(member);
    }
    const moved = this.walk();
    for (const member of this.members.values()) {
      const moves = moved
        .filter(({ id }) => id !== member.id)
        .map(({ id, x, y, dir }) => ({ id, x, y, dir }));
      if (moves.length > 0) member.outbox.push({ type: 'Moves', moves });
      const msgs = member.outbox.splice(0);
      if (member.socket && msgs.length > 0) this.push(member.socket, msgs);
    }
  }

  private walk(): Member[] {
    const moved: Member[] = [];
    for (const member of this.members.values()) {
      if (member.wanders && this.tick % 3 === member.id % 3) {
        const turn = Math.random() < 0.2;
        member.steps.push({ seq: 0, dir: turn ? Math.floor(Math.random() * 4) : member.dir });
      }
      const now = this.tick * TICK_MS;
      const stepMs = stepMsOf(member.boons);
      let stepped = false;
      // 한 칸이 한 틱보다 짧은 사람만 한 틱에 두 칸까지 걷는다.
      for (let left = stepMs < TICK_MS ? 2 : 1; left > 0 && now >= member.readyAt; left--) {
        const step = member.steps.shift();
        if (!step) break;
        stepped = true;
        member.dir = step.dir;
        const [dx, dy] = DELTA[step.dir]!;
        const ok = map.isWalkable(member.x + dx, member.y + dy);
        if (ok) {
          member.x += dx;
          member.y += dy;
          member.readyAt = Math.max(member.readyAt, now - STEP_GRACE_MS) + stepMs;
          visit(member);
        } else if (member.wanders) member.dir = Math.floor(Math.random() * 4);
        member.outbox.push({ type: 'StepAck', seq: step.seq, x: member.x, y: member.y, ok });
        if (!ok) break;
      }
      if (stepped) moved.push(member);
    }
    return moved;
  }
}

function waiting(seconds: number): ServerMsg {
  return {
    type: 'Boss', state: BossState.Waiting, next_in: seconds, id: 0, x: BOSS.x, y: BOSS.y, hp: 0,
    max_hp: 0,
  };
}

/** 고른 종류의 1단계 일반 무기를 들고 체력 물약 5개를 가진 새 캐릭터. */
function create(name: string, weapon: number, { boons, ...change }: Change = {}): Member {
  const member: Member = {
    id: 0, name, level: 1, exp: 0, hp: 0, mp: 0, gold: 0, hpPotion: 5, mpPotion: 0,
    items: [{ uid: 1, item: (weapon - 1) * 6 + 1, plus: 0, slot: Slot.Main }], nextUid: 2,
    focus: { counts: Array<number>(WEAPONS.length).fill(0), band: FocusBand.None },
    boons: { ...NO_BOONS, ...boons },
    blocked: [], visited: 1, travelledAt: -Infinity, admin: false, guest: true, revivesAt: null,
    look: 0, lookedAt: -Infinity,
    ...TOWN_CENTER, dir: 0, steps: [], readyAt: 0,
    cooldowns: new Map(), statuses: new Map(), rain: null, wanders: false, outbox: [], socket: null,
    ...change,
  };
  return Object.assign(member, vitals(member), change);
}

function vitals(member: Member): { hp: number; mp: number } {
  const { hp, mp } = fullOf(member);
  return { hp, mp };
}
