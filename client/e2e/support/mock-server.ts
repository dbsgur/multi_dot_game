import { readFileSync } from 'node:fs';
import type { Page, WebSocketRoute } from '@playwright/test';
import { WorldMap } from '../../src/game/map';
import { DELTA } from '../../src/game/motion';
import {
  Channel,
  PROTOCOL_VERSION,
  type ClientMsg,
  type ServerMsg,
  decodeClient,
  encodeFrame,
} from '../../src/net/protocol';

const map = new WorldMap(
  new Uint8Array(readFileSync(new URL('../../../shared/map.bin', import.meta.url))),
);

interface Member {
  id: number;
  name: string;
  job: number;
  x: number;
  y: number;
  dir: number;
  steps: { seq: number; dir: number }[];
  readyAt: number;
  outbox: ServerMsg[];
  socket: WebSocketRoute | null;
}

/** 화면만 시험할 때 쓰는 가짜 서버. 모두가 서로를 보고, 걷기와 대화만 흉내 낸다. */
export class MockServer {
  readonly received: ClientMsg[] = [];
  /** 끊긴 상황을 만들 때 켠다. */
  down = false;
  private readonly members = new Map<number, Member>();
  private readonly accounts = new Map<string, { name: string; job: number }>();
  private nextId = 1;
  private tick = 1000;
  private readonly timer = setInterval(() => this.update(), 100);

  constructor(private readonly spawn = { x: 128, y: 128 }) {}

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
    });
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
    if (msg.type === 'Step') member.steps.push(msg);
    else if (msg.type === 'Ping') member.outbox.push({ type: 'Pong', t: msg.t });
    else if (msg.type === 'Chat') {
      const { id, name } = member;
      this.broadcast({ type: 'Chat', channel: Channel.Say, id, name, text: msg.text });
    }
  }

  private update(): void {
    this.tick += 1;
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

function enter({ id, x, y, dir, job, name }: Member): ServerMsg {
  return {
    type: 'EnterPlayer', id, x, y, dir, job, level: 1, hp_pct: 100, weapon: 0, flags: 0, name,
  };
}
