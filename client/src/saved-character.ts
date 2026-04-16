import type { Worn } from './game/worn';

const KEY = 'character';

export interface SavedCharacter {
  token: string;
  name: string;
  /** 마지막으로 손에 든 무기의 종류. 로그인한 직후처럼 아직 모르면 null. */
  weapon: number | null;
  /** 마지막으로 본 내 모습. 아직 모르면 null. */
  look: number | null;
  /** 마지막으로 끼고 있던 것. 처음 화면의 그림에 쓴다. 아직 모르면 null. */
  worn: Worn | null;
  /** 가입한 아이디. 게스트면 null. */
  account: string | null;
}

export function loadCharacter(): SavedCharacter | null {
  try {
    return parse(localStorage.getItem(KEY));
  } catch {
    return null;
  }
}

/** 저장소를 막아 둔 브라우저에서도 이번 접속은 되어야 하므로 실패를 무시한다. */
export function saveCharacter(character: SavedCharacter): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(character));
  } catch {
    console.warn('캐릭터를 저장하지 못했습니다');
  }
}

/** 그사이 다른 탭에서 만든 캐릭터는 덮어쓰지 않는다. `token`은 지금까지 쓰던 것. */
export function updateCharacter(token: string, character: SavedCharacter): void {
  if (loadCharacter()?.token === token) saveCharacter(character);
}

/** 그사이 다른 탭에서 만든 캐릭터는 지우지 않는다. 토큰을 잃으면 되찾을 수 없다. */
export function forgetCharacter(token: string): void {
  if (loadCharacter()?.token !== token) return;
  try {
    localStorage.removeItem(KEY);
  } catch {
    // 저장소를 쓸 수 없으면 지울 것도 없다.
  }
}

/** 토큰과 이름만 있으면 이어할 수 있다. 나머지는 없거나 이상해도 버리지 않는다. */
export function parse(text: string | null): SavedCharacter | null {
  let value: unknown;
  try {
    value = JSON.parse(text ?? 'null');
  } catch {
    return null;
  }
  if (typeof value !== 'object' || value === null) return null;
  const { token, name, weapon, look, worn, account } = value as Partial<Record<keyof SavedCharacter, unknown>>;
  if (typeof token !== 'string' || typeof name !== 'string') return null;
  return {
    token,
    name,
    weapon: typeof weapon === 'number' ? weapon : null,
    look: typeof look === 'number' ? look : null,
    worn: parseWorn(worn),
    account: typeof account === 'string' ? account : null,
  };
}

function parseWorn(value: unknown): Worn | null {
  if (typeof value !== 'object' || value === null) return null;
  const { weapon, armor, accessory } = value as Partial<Record<keyof Worn, unknown>>;
  if (typeof weapon !== 'number' || typeof armor !== 'number' || typeof accessory !== 'number') return null;
  return { weapon, armor, accessory };
}

const NUDGED_KEY = 'signup-asked';

/** 이 캐릭터에게 가입을 이미 권했는지. 새로고침해도 다시 권하지 않는다. */
export function wasNudged(name: string): boolean {
  try {
    return localStorage.getItem(NUDGED_KEY) === name;
  } catch {
    return false;
  }
}

export function markNudged(name: string): void {
  try {
    localStorage.setItem(NUDGED_KEY, name);
  } catch {
    // 저장하지 못하면 다음에 한 번 더 권할 뿐이다.
  }
}
