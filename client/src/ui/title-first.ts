import type { SavedCharacter } from '../saved-character';

/** 게임에서 처음 화면으로 돌아온 까닭. */
export interface CameBack {
  /** 화면에 보여 줄 이유. */
  notice: string | null;
  /** 다시 로그인할 아이디. 이 브라우저가 모르면 빈 글자, 로그인할 일이 아니면 null. */
  loginAs: string | null;
}

export type TitleScreen = 'login' | 'resume' | 'touch' | 'start';

/** 맨 먼저 보여 줄 화면. 고르고 나면 유저가 단추로 옮겨 다닌다. */
export function firstScreen({ saved, loginAs, touchOnly, signupsOpen }: {
  saved: SavedCharacter | null;
  loginAs: string | null;
  touchOnly: boolean;
  signupsOpen: boolean;
}): TitleScreen {
  // 하던 캐릭터로 돌아가려는 사람이다. 다른 탭에서 만든 캐릭터가 저장되어 있어도 먼저다.
  if (loginAs !== null) return 'login';
  if (saved) return 'resume';
  if (touchOnly) return 'touch';
  return signupsOpen ? 'start' : 'login';
}
