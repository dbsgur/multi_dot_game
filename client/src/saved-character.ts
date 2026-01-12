const KEY = 'character';

export interface SavedCharacter {
  token: string;
  name: string;
  job: number;
}

export function loadCharacter(): SavedCharacter | null {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? 'null');
    return isCharacter(saved) ? saved : null;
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

/** 그사이 다른 탭에서 만든 캐릭터는 지우지 않는다. 토큰을 잃으면 되찾을 수 없다. */
export function forgetCharacter(token: string): void {
  if (loadCharacter()?.token !== token) return;
  try {
    localStorage.removeItem(KEY);
  } catch {
    // 저장소를 쓸 수 없으면 지울 것도 없다.
  }
}

function isCharacter(value: unknown): value is SavedCharacter {
  if (typeof value !== 'object' || value === null) return false;
  const { token, name, job } = value as Partial<SavedCharacter>;
  return typeof token === 'string' && typeof name === 'string' && typeof job === 'number';
}
