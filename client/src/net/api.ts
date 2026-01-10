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

export interface Guest {
  token: string;
  name: string;
}

/** `message`는 그대로 화면에 보여 줄 수 있는 한국어 문장이다. */
export class ApiError extends Error {
  override name = 'ApiError';
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let response: Response;
  try {
    response = await fetch(API_BASE + path, { ...init, signal: AbortSignal.timeout(TIMEOUT_MS) });
  } catch {
    throw new ApiError('서버에 연결할 수 없습니다. 잠시 뒤 다시 시도해 주세요.');
  }
  const body: unknown = await response.json().catch(() => null);
  if (response.ok && body !== null) return body as T;
  const message = (body as { message?: unknown } | null)?.message;
  throw new ApiError(
    typeof message === 'string' ? message : `서버 오류가 발생했습니다. (${response.status})`,
  );
}

export function fetchInfo(): Promise<ServerInfo> {
  return request('/api/info');
}

export function createGuest(nickname: string, job: number): Promise<Guest> {
  return request('/api/guest', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ nickname, job }),
  });
}
