import { FrameSplitter, withLength } from './frame-splitter';

export type TransportKind = 'webtransport' | 'websocket';

export interface TransportHandlers {
  onFrame(frame: Uint8Array): void;
  /** 연결이 열린 뒤 어떤 이유로든 끝났을 때 한 번만 불린다. */
  onClose(): void;
}

export interface Transport {
  readonly kind: TransportKind;
  send(frame: Uint8Array<ArrayBuffer>): void;
  close(): void;
}

export interface WebTransportEndpoint {
  url: string;
  /** 개발용 자체 서명 인증서의 SHA-256(base64). */
  cert_hash?: string | null;
}

export const WEBTRANSPORT_TIMEOUT_MS = 3000;
const WEBSOCKET_TIMEOUT_MS = 8000;

function timeout(ms: number): { promise: Promise<never>; cancel(): void } {
  let timer: ReturnType<typeof setTimeout>;
  const promise = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error('timeout')), ms);
  });
  return { promise, cancel: () => clearTimeout(timer) };
}

async function readAll(stream: ReadableStream, onChunk: (chunk: Uint8Array) => void) {
  const reader = stream.getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return;
    onChunk(value);
  }
}

export async function openWebTransport(
  endpoint: WebTransportEndpoint,
  handlers: TransportHandlers,
): Promise<Transport> {
  const options: WebTransportOptions = { congestionControl: 'low-latency' };
  if (endpoint.cert_hash) {
    const value = Uint8Array.from(atob(endpoint.cert_hash), (c) => c.charCodeAt(0));
    options.serverCertificateHashes = [{ algorithm: 'sha-256', value }];
  }
  const wt = new WebTransport(endpoint.url, options);
  const closed = wt.closed.then(
    () => {},
    () => {},
  );

  const limit = timeout(WEBTRANSPORT_TIMEOUT_MS);
  let stream: WebTransportBidirectionalStream;
  try {
    stream = await Promise.race([
      wt.ready.then(() => wt.createBidirectionalStream()),
      limit.promise,
    ]);
  } catch (error) {
    wt.close();
    throw error;
  } finally {
    limit.cancel();
  }

  const writer = stream.writable.getWriter();
  const splitter = new FrameSplitter();
  // 서버가 스트림만 닫는 경우도 있어 읽기가 끝나면 연결 전체를 닫는다.
  const streamEnded = readAll(stream.readable, (chunk) => {
    for (const frame of splitter.push(chunk)) handlers.onFrame(frame);
  }).catch(() => {});
  readAll(wt.datagrams.readable, (frame) => handlers.onFrame(frame)).catch(() => {});
  void Promise.race([closed, streamEnded]).then(() => {
    try {
      wt.close();
    } catch {
      // 이미 닫힌 연결이다.
    }
    handlers.onClose();
  });

  return {
    kind: 'webtransport',
    send: (frame) => void writer.write(withLength(frame)).catch(() => {}),
    close: () => wt.close(),
  };
}

export function openWebSocket(url: string, handlers: TransportHandlers): Promise<Transport> {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    ws.binaryType = 'arraybuffer';
    const timer = setTimeout(() => ws.close(), WEBSOCKET_TIMEOUT_MS);
    let opened = false;

    ws.onopen = () => {
      opened = true;
      clearTimeout(timer);
      resolve({
        kind: 'websocket',
        send(frame) {
          if (ws.readyState === WebSocket.OPEN) ws.send(frame);
        },
        close: () => ws.close(),
      });
    };
    ws.onmessage = ({ data }: MessageEvent<ArrayBuffer>) => handlers.onFrame(new Uint8Array(data));
    ws.onclose = () => {
      clearTimeout(timer);
      if (opened) handlers.onClose();
      else reject(new Error('websocket failed'));
    };
  });
}

export type TransportPreference = 'auto' | TransportKind;

export interface Endpoints {
  webTransport: WebTransportEndpoint | null;
  webSocketUrl: string;
}

export type Dial = (endpoints: Endpoints, handlers: TransportHandlers) => Promise<Transport>;

/**
 * WebTransport를 먼저 시도하고 안 되면 WebSocket으로 넘어간다.
 * UDP가 막힌 곳에서 다시 접속할 때마다 3초씩 기다리지 않도록 실패를 기억한다.
 */
export function createDialer(
  preference: TransportPreference,
  open = { webTransport: openWebTransport, webSocket: openWebSocket },
  supported = 'WebTransport' in globalThis,
): Dial {
  let blocked = false;
  return async ({ webTransport, webSocketUrl }, handlers) => {
    if (preference === 'websocket' || !supported || !webTransport || blocked) {
      if (preference === 'webtransport') throw new Error('webtransport unavailable');
      return open.webSocket(webSocketUrl, handlers);
    }
    try {
      return await open.webTransport(webTransport, handlers);
    } catch (error) {
      if (preference === 'webtransport') throw error;
      const transport = await open.webSocket(webSocketUrl, handlers);
      // 둘 다 실패했다면 서버가 내려간 것이므로 WebSocket이 열렸을 때만 기억한다.
      blocked = true;
      return transport;
    }
  };
}
