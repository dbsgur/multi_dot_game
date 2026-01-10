import { describe, expect, it, vi } from 'vitest';
import { type Transport, type TransportKind, createDialer } from './transport';

const endpoints = { webTransport: { url: 'https://a' }, webSocketUrl: 'wss://a/ws' };
const handlers = { onFrame() {}, onClose() {} };

function opener(kind: TransportKind) {
  return vi.fn(async (): Promise<Transport> => ({ kind, send() {}, close() {} }));
}

function setup() {
  return { webTransport: opener('webtransport'), webSocket: opener('websocket') };
}

describe('createDialer', () => {
  it('WebTransport가 되면 그대로 쓴다', async () => {
    const open = setup();
    const dial = createDialer('auto', open, true);
    expect((await dial(endpoints, handlers)).kind).toBe('webtransport');
    expect(open.webSocket).not.toHaveBeenCalled();
  });

  it('한 번 막히면 다음 접속부터 WebSocket으로 바로 간다', async () => {
    const open = setup();
    open.webTransport.mockRejectedValue(new Error('timeout'));
    const dial = createDialer('auto', open, true);
    expect((await dial(endpoints, handlers)).kind).toBe('websocket');
    expect((await dial(endpoints, handlers)).kind).toBe('websocket');
    expect(open.webTransport).toHaveBeenCalledTimes(1);
  });

  it('서버가 내려가 둘 다 실패한 것은 막힌 것으로 치지 않는다', async () => {
    const open = setup();
    open.webTransport.mockRejectedValueOnce(new Error('down'));
    open.webSocket.mockRejectedValueOnce(new Error('down'));
    const dial = createDialer('auto', open, true);
    await expect(dial(endpoints, handlers)).rejects.toThrow('down');
    expect((await dial(endpoints, handlers)).kind).toBe('webtransport');
  });

  it('지원하지 않거나 서버가 꺼 두었거나 WebSocket을 고르면 시도하지 않는다', async () => {
    const open = setup();
    const kinds = [
      await createDialer('auto', open, false)(endpoints, handlers),
      await createDialer('auto', open, true)({ ...endpoints, webTransport: null }, handlers),
      await createDialer('websocket', open, true)(endpoints, handlers),
    ].map(({ kind }) => kind);
    expect(kinds).toEqual(['websocket', 'websocket', 'websocket']);
    expect(open.webTransport).not.toHaveBeenCalled();
  });
});
