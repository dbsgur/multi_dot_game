import type { WebTransportEndpoint } from './transport';

const API_BASE = (import.meta.env.VITE_API_BASE ?? 'http://localhost:8090').replace(/\/$/, '');
const TIMEOUT_MS = 8000;

export const WEBSOCKET_URL = `${API_BASE.replace(/^http/, 'ws')}/ws`;

export interface ServerInfo {
  protocol: number;
  map_hash: number;
  online: number;
  signups_open: boolean;
  wt: WebTransportEndpoint | null;
}

/** 게스트, 가입, 로그인이 모두 같은 것을 돌려준다. */
export interface Session {
  token: string;
  name: string;
}

/** `message`는 그대로 화면에 보여 줄 수 있는 한국어 문장이다. */
export class ApiError extends Error {
  override name = 'ApiError';

  /** `code`는 서버가 정한 이유. 서버에 닿지 못했으면 null. */
  constructor(
    message: string,
    readonly code: string | null = null,
  ) {
    super(message);
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let response: Response;
  try {
    response = await fetch(API_BASE + path, { ...init, signal: AbortSignal.timeout(TIMEOUT_MS) });
  } catch {
    throw new ApiError('서버에 연결할 수 없습니다. 잠시 뒤 다시 시도해 주세요.');
  }
  if (response.status === 204) return undefined as T;
  const body: unknown = await response.json().catch(() => null);
  if (response.ok && body !== null) return body as T;
  const { error, message } = (body ?? {}) as { error?: unknown; message?: unknown };
  throw new ApiError(
    typeof message === 'string' ? message : `서버 오류가 발생했습니다. (${response.status})`,
    typeof error === 'string' ? error : null,
  );
}

function post<T>(path: string, body: object, token?: string): Promise<T> {
  return request(path, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      ...(token === undefined ? {} : { authorization: `Bearer ${token}` }),
    },
    body: JSON.stringify(body),
  });
}

export interface Credentials {
  id: string;
  password: string;
}

export interface NewCharacter {
  nickname: string;
  /** 처음 들고 시작할 무기의 종류. 1~9. */
  weapon: number;
  /** 고른 모습. `game/look.ts`의 `packLook`으로 묶은 값이다. */
  look: number;
}

export function fetchInfo(): Promise<ServerInfo> {
  return request('/api/info');
}

export function createGuest(character: NewCharacter): Promise<Session> {
  return post('/api/guest', character);
}

/** 게스트로 하던 캐릭터가 그대로 이어진다. 받은 토큰을 쓰고 옛 토큰은 버린다. */
export function registerGuest(token: string, credentials: Credentials): Promise<Session> {
  return post('/api/register', credentials, token);
}

export function registerNew(credentials: Credentials, character: NewCharacter): Promise<Session> {
  return post('/api/register', { ...credentials, ...character });
}

export function login(credentials: Credentials): Promise<Session> {
  return post('/api/login', credentials);
}

export function logout(token: string): Promise<void> {
  return post('/api/logout', {}, token);
}

/** 다른 기기의 토큰은 모두 무효가 된다. */
export function changePassword(token: string, old: string, next: string): Promise<{ token: string }> {
  return post('/api/password', { old, new: next }, token);
}

export function withdraw(token: string, password: string): Promise<void> {
  return post('/api/withdraw', { password }, token);
}
