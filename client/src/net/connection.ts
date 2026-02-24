import type { ServerInfo } from './api';
import {
  type ClientMsg,
  KickReason,
  PROTOCOL_VERSION,
  type ServerFrame,
  type ServerMsgOf,
  decodeFrame,
  encodeClient,
} from './protocol';
import type { Dial, Transport, TransportKind } from './transport';

const PING_EVERY_MS = 2000;
const SILENCE_LIMIT_MS = 10_000;
const RETRY_BASE_MS = 1000;
const RETRY_MAX_MS = 15_000;
/** 이만큼은 붙어 있어야 재시도 간격을 처음으로 되돌린다. */
const STABLE_MS = 5000;

export type EndReason = 'outdated' | 'bad_token' | 'replaced' | 'banned' | 'kicked' | 'deleted';

export type ConnectionState =
  | { phase: 'connecting' }
  | { phase: 'online' }
  /** `text`는 서버가 끊으면서 알려 준 이유. */
  | { phase: 'waiting'; attempt: number; text: string | null }
  | { phase: 'ended'; reason: EndReason; text: string };

/** 다시 접속해도 소용없거나, 저절로 다시 접속하면 안 되는 사유. */
const FINAL_KICKS: Partial<Record<number, EndReason>> = {
  [KickReason.BadToken]: 'bad_token',
  [KickReason.Version]: 'outdated',
  [KickReason.Replaced]: 'replaced',
  [KickReason.Admin]: 'kicked',
  [KickReason.Banned]: 'banned',
  [KickReason.Deleted]: 'deleted',
};

const OUTDATED_TEXT = '게임이 업데이트되었습니다. 새로고침해 주세요.';

export interface ConnectionOptions {
  /** 접속할 때마다 묻는다. 가입하거나 비밀번호를 바꾸면 접속은 그대로인 채 바뀐다. */
  token(): string;
  mapHash: number;
  webSocketUrl: string;
  loadInfo(): Promise<ServerInfo>;
  dial: Dial;
  onFrame(frame: ServerFrame): void;
  onState(state: ConnectionState): void;
}

export class Connection {
  rtt: number | null = null;

  /** 예전 연결에서 뒤늦게 오는 콜백을 걸러 낸다. */
  private session = 0;
  private transport: Transport | null = null;
  private online = false;
  private onlineAt = 0;
  private attempt = 0;
  /** 서버가 끊으면서 알려 준 이유. 다시 접속될 때까지 남긴다. */
  private reason: string | null = null;
  /** 이번 접속에 쓴 토큰. */
  private token = '';
  /** 토큰이 틀려 새 토큰으로 이미 한 번 더 접속해 봤다. */
  private renewed = false;
  private waitingReplySince: number | null = null;
  private pingTimer: ReturnType<typeof setInterval> | undefined;
  private retryTimer: ReturnType<typeof setTimeout> | undefined;

  constructor(private readonly options: ConnectionOptions) {}

  get kind(): TransportKind | null {
    return this.online ? (this.transport?.kind ?? null) : null;
  }

  start(): void {
    this.drop();
    this.attempt = 0;
    this.reason = null;
    this.renewed = false;
    void this.open();
  }

  close(): void {
    this.drop();
  }

  send(msg: ClientMsg): boolean {
    if (!this.online || !this.transport) return false;
    this.transport.send(encodeClient(msg));
    return true;
  }

  private async open(): Promise<void> {
    const { loadInfo, dial, mapHash, webSocketUrl, onState } = this.options;
    const session = this.session;
    const current = () => session === this.session;
    onState({ phase: 'connecting' });
    try {
      const info = await loadInfo();
      if (!current()) return;
      if (info.protocol !== PROTOCOL_VERSION || info.map_hash !== mapHash) {
        this.end('outdated', OUTDATED_TEXT);
        return;
      }
      const transport = await dial(
        { webTransport: info.wt, webSocketUrl },
        {
          onFrame: (bytes) => current() && this.receive(bytes),
          onClose: () => current() && this.retry(),
        },
      );
      if (!current()) {
        transport.close();
        return;
      }
      this.transport = transport;
      this.waitingReplySince = performance.now();
      this.pingTimer = setInterval(() => this.heartbeat(), PING_EVERY_MS);
      this.token = this.options.token();
      transport.send(encodeClient({ type: 'Hello', version: PROTOCOL_VERSION, token: this.token }));
    } catch {
      if (current()) this.retry();
    }
  }

  private receive(bytes: Uint8Array): void {
    this.waitingReplySince = null;
    let frame: ServerFrame;
    try {
      frame = decodeFrame(bytes);
    } catch (error) {
      console.error('프레임을 해석할 수 없어 다시 접속합니다', error);
      this.retry();
      return;
    }
    for (const msg of frame.msgs) {
      if (msg.type === 'Welcome') this.welcome(msg);
      else if (msg.type === 'Pong') this.rtt = ((performance.now() >>> 0) - msg.t) >>> 0;
      else if (msg.type === 'Kick') {
        if (msg.reason === KickReason.BadToken && this.renew()) return;
        const reason = FINAL_KICKS[msg.reason];
        if (reason) this.end(reason, reason === 'outdated' ? OUTDATED_TEXT : msg.text);
        else this.retry(msg.text);
        return;
      }
    }
    if (this.online) this.options.onFrame(frame);
  }

  private welcome(msg: ServerMsgOf<'Welcome'>): void {
    if (msg.version !== PROTOCOL_VERSION || msg.map_hash !== this.options.mapHash) {
      this.end('outdated', OUTDATED_TEXT);
      return;
    }
    this.online = true;
    this.onlineAt = performance.now();
    this.reason = null;
    this.renewed = false;
    this.options.onState({ phase: 'online' });
    this.ping();
  }

  private heartbeat(): void {
    const since = this.waitingReplySince;
    if (since !== null && performance.now() - since > SILENCE_LIMIT_MS) this.retry();
    else if (this.online) this.ping();
  }

  private ping(): void {
    const now = performance.now();
    this.waitingReplySince ??= now;
    this.send({ type: 'Ping', t: now >>> 0 });
  }

  /** 그사이 다른 탭에서 토큰이 바뀌었으면 그것으로 한 번만 더 접속한다. */
  private renew(): boolean {
    if (this.renewed || this.options.token() === this.token) return false;
    this.renewed = true;
    this.drop();
    void this.open();
    return true;
  }

  private retry(text: string | null = null): void {
    if (this.online && performance.now() - this.onlineAt > STABLE_MS) this.attempt = 0;
    this.drop();
    this.attempt += 1;
    this.reason = text ?? this.reason;
    // 서버가 다시 뜰 때 모두가 한꺼번에 몰리지 않게 흩뜨린다.
    const limit = Math.min(RETRY_MAX_MS, RETRY_BASE_MS * 2 ** (this.attempt - 1));
    const delay = limit * (0.5 + Math.random() / 2);
    this.retryTimer = setTimeout(() => void this.open(), delay);
    this.options.onState({ phase: 'waiting', attempt: this.attempt, text: this.reason });
  }

  private end(reason: EndReason, text: string): void {
    this.drop();
    this.options.onState({ phase: 'ended', reason, text });
  }

  private drop(): void {
    this.session += 1;
    clearInterval(this.pingTimer);
    clearTimeout(this.retryTimer);
    this.transport?.close();
    this.transport = null;
    this.online = false;
    this.rtt = null;
    this.waitingReplySince = null;
  }
}
