import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Connection, type ConnectionState } from './connection';
import {
  type ClientMsg,
  KickReason,
  PROTOCOL_VERSION,
  type ServerFrame,
  type ServerMsg,
  decodeClient,
  encodeFrame,
} from './protocol';
import type { TransportHandlers } from './transport';

const MAP_HASH = 0xdeadbeef;
const welcome: ServerMsg = {
  type: 'Welcome', version: PROTOCOL_VERSION, self_id: 7, map_hash: MAP_HASH, x: 1, y: 2, dir: 0,
  guest: true, admin: false, look: 0, name: '나그네',
};

/** 접속할 때마다 하나씩 생기는 가짜 서버 쪽 연결. */
class Peer {
  readonly received: ClientMsg[] = [];
  closed = false;
  constructor(private readonly handlers: TransportHandlers) {}

  push(...msgs: ServerMsg[]): void {
    this.handlers.onFrame(encodeFrame({ tick: 1, msgs }));
  }

  raw(bytes: Uint8Array): void {
    this.handlers.onFrame(bytes);
  }

  hangUp(): void {
    this.handlers.onClose();
  }
}

function setup(info = { protocol: PROTOCOL_VERSION, map_hash: MAP_HASH }) {
  /** 저장소에 있는 토큰. 다른 탭에서 바꿀 수 있다. */
  const stored = { token: 'token' };
  const peers: Peer[] = [];
  const states: ConnectionState[] = [];
  const frames: ServerFrame[] = [];
  const connection = new Connection({
    token: () => stored.token,
    mapHash: MAP_HASH,
    webSocketUrl: 'ws://a/ws',
    loadInfo: async () => ({ online: 0, signups_open: true, wt: null, ...info }),
    dial: async (_endpoints, handlers) => {
      const peer = new Peer(handlers);
      peers.push(peer);
      return {
        kind: 'websocket',
        send: (frame) => void peer.received.push(decodeClient(frame)),
        close: () => {
          peer.closed = true;
        },
      };
    },
    onFrame: (frame) => frames.push(frame),
    onState: (state) => states.push(state),
  });
  return { connection, peers, states, frames, stored };
}

const flush = () => vi.advanceTimersByTimeAsync(0);

describe('Connection', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.spyOn(Math, 'random').mockReturnValue(1);
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('Hello를 먼저 보내고 Welcome을 받으면 온라인이 된다', async () => {
    const { connection, peers, states, frames } = setup();
    connection.start();
    await flush();
    expect(peers[0]!.received).toEqual([{ type: 'Hello', version: PROTOCOL_VERSION, token: 'token' }]);
    expect(connection.send({ type: 'Step', seq: 1, dir: 0 })).toBe(false);

    peers[0]!.push(welcome);
    expect(states.at(-1)).toEqual({ phase: 'online' });
    expect(frames).toHaveLength(1);
    expect(connection.kind).toBe('websocket');

    const ping = peers[0]!.received.at(-1)!;
    if (ping.type !== 'Ping') throw new Error('접속하면 바로 Ping을 보내야 한다');
    await vi.advanceTimersByTimeAsync(40);
    peers[0]!.push({ type: 'Pong', t: ping.t });
    expect(connection.rtt).toBe(40);
  });

  it('끊기면 간격을 늘려 가며 다시 접속하고, 옛 연결의 메시지는 무시한다', async () => {
    const { connection, peers, states, frames } = setup();
    connection.start();
    await flush();
    peers[0]!.push(welcome);
    peers[0]!.hangUp();
    expect(states.at(-1)).toEqual({ phase: 'waiting', attempt: 1, text: null });
    await vi.advanceTimersByTimeAsync(1000);
    expect(peers).toHaveLength(2);

    peers[0]!.push(welcome);
    expect(frames).toHaveLength(1);

    peers[1]!.hangUp();
    await vi.advanceTimersByTimeAsync(1999);
    expect(peers).toHaveLength(2);
    await vi.advanceTimersByTimeAsync(1);
    expect(peers).toHaveLength(3);

    peers[2]!.push(welcome);
    await vi.advanceTimersByTimeAsync(6000);
    peers[2]!.hangUp();
    expect(states.at(-1)).toEqual({ phase: 'waiting', attempt: 1, text: null });
  });

  it('토큰이 바뀌어도 접속은 그대로이고, 다시 접속할 때 새 토큰을 쓴다', async () => {
    const { connection, peers, stored } = setup();
    connection.start();
    await flush();
    peers[0]!.push(welcome);
    stored.token = 'new';
    expect(connection.kind).toBe('websocket');
    peers[0]!.hangUp();
    await vi.advanceTimersByTimeAsync(1000);
    expect(peers[1]!.received).toEqual([{ type: 'Hello', version: PROTOCOL_VERSION, token: 'new' }]);
  });

  it('토큰이 틀렸는데 그사이 새 토큰이 생겼으면 그것으로 한 번만 더 접속한다', async () => {
    const { connection, peers, states, stored } = setup();
    const refuse = (peer: Peer) => {
      peer.push({ type: 'Kick', reason: KickReason.BadToken, text: '사유' });
      peer.hangUp();
    };
    connection.start();
    await flush();
    stored.token = 'new';
    refuse(peers[0]!);
    await flush();
    expect(peers).toHaveLength(2);
    expect(peers[1]!.received).toEqual([{ type: 'Hello', version: PROTOCOL_VERSION, token: 'new' }]);
    expect(states.some(({ phase }) => phase === 'ended')).toBe(false);

    // 또 바뀌었어도 되풀이하지 않는다.
    stored.token = 'newer';
    refuse(peers[1]!);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(peers).toHaveLength(2);
    expect(states.at(-1)).toMatchObject({ phase: 'ended', reason: 'bad_token' });
  });

  it('새 토큰으로 접속한 뒤에는 다음에 또 바뀌어도 이어진다', async () => {
    const { connection, peers, stored } = setup();
    connection.start();
    await flush();
    for (const [i, token] of ['second', 'third'].entries()) {
      peers[i]!.push(welcome);
      stored.token = token;
      peers[i]!.push({ type: 'Kick', reason: KickReason.BadToken, text: '사유' });
      await flush();
      expect(peers).toHaveLength(i + 2);
      expect(peers[i + 1]!.received[0]).toMatchObject({ type: 'Hello', token });
    }
  });

  it.each([
    [KickReason.BadToken, 'bad_token'],
    [KickReason.Version, 'outdated'],
    [KickReason.Replaced, 'replaced'],
    [KickReason.Banned, 'banned'],
    [KickReason.Admin, 'kicked'],
    [KickReason.Deleted, 'deleted'],
  ])('%i번 사유로 끊기면 다시 접속하지 않는다', async (code, reason) => {
    const { connection, peers, states } = setup();
    connection.start();
    await flush();
    peers[0]!.push(welcome);
    peers[0]!.push({ type: 'Kick', reason: code, text: '사유' });
    peers[0]!.hangUp();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(states.at(-1)).toMatchObject({ phase: 'ended', reason });
    expect(peers).toHaveLength(1);
    expect(peers[0]!.closed).toBe(true);
  });

  it('서버가 가득 찼거나 점검 중이면 다시 접속될 때까지 이유를 남긴다', async () => {
    const { connection, peers, states } = setup();
    connection.start();
    await flush();
    peers[0]!.push({ type: 'Kick', reason: KickReason.ServerFull, text: '가득 참' });
    peers[0]!.hangUp();
    expect(states.at(-1)).toEqual({ phase: 'waiting', attempt: 1, text: '가득 참' });
    await vi.advanceTimersByTimeAsync(1000);
    peers[1]!.push(welcome, { type: 'Kick', reason: KickReason.Shutdown, text: '점검' });
    peers[1]!.hangUp();
    expect(states.at(-1)).toEqual({ phase: 'waiting', attempt: 2, text: '점검' });
    await vi.advanceTimersByTimeAsync(2000);
    peers[2]!.hangUp();
    expect(states.at(-1)).toEqual({ phase: 'waiting', attempt: 3, text: '점검' });
    await vi.advanceTimersByTimeAsync(4000);
    peers[3]!.push(welcome);
    peers[3]!.hangUp();
    expect(states.at(-1)).toEqual({ phase: 'waiting', attempt: 4, text: null });
  });

  it.each([
    { protocol: PROTOCOL_VERSION + 1, map_hash: MAP_HASH },
    { protocol: PROTOCOL_VERSION, map_hash: 1 },
  ])(
    '버전이나 맵이 다르면 접속하지 않고 새로고침을 안내한다',
    async (info) => {
      const { connection, peers, states } = setup(info);
      connection.start();
      await flush();
      expect(peers).toHaveLength(0);
      expect(states.at(-1)).toMatchObject({ phase: 'ended', reason: 'outdated' });
    },
  );

  it('서버가 조용해지면 끊고 다시 접속한다', async () => {
    const { connection, peers } = setup();
    connection.start();
    await flush();
    peers[0]!.push(welcome);
    await vi.advanceTimersByTimeAsync(9000);
    expect(peers[0]!.closed).toBe(false);
    await vi.advanceTimersByTimeAsync(5000);
    expect(peers[0]!.closed).toBe(true);
    expect(peers).toHaveLength(2);
  });

  it('깨진 프레임을 받으면 다시 접속한다', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { connection, peers, states } = setup();
    connection.start();
    await flush();
    peers[0]!.raw(Uint8Array.of(1, 0, 0, 0, 0xff));
    expect(states.at(-1)).toEqual({ phase: 'waiting', attempt: 1, text: null });
    expect(error).toHaveBeenCalled();
  });

  it('닫으면 진행 중이던 접속도 버린다', async () => {
    const { connection, peers } = setup();
    connection.start();
    connection.close();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(peers).toHaveLength(0);
  });
});
