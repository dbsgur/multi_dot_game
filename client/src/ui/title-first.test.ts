import { describe, expect, it } from 'vitest';
import type { SavedCharacter } from '../saved-character';
import { type TitleScreen, firstScreen } from './title-first';

const guest: SavedCharacter = { token: 't', name: '하늘', weapon: 1, look: null, worn: null, account: null };
const member: SavedCharacter = { ...guest, account: 'skyblue' };
const SAVED = { '저장된 것 없음': null, 게스트: guest, '가입한 캐릭터': member };

/**
 * 돌아온 까닭마다 다시 로그인할 아이디. 처음 열었거나, "처음 화면으로"를 눌렀거나, 정지됐거나,
 * 게스트를 찾을 수 없거나, 탈퇴했으면 다시 로그인할 일이 아니다.
 */
const CAME_BACK = { '로그인할 일이 아님': null, '로그아웃이나 풀린 로그인': 'skyblue', '아이디를 모름': '' };

/** [저장된 것, 돌아온 까닭, 가입이 열렸을 때, 닫혔을 때] */
const TABLE: [keyof typeof SAVED, keyof typeof CAME_BACK, TitleScreen, TitleScreen][] = [
  ['저장된 것 없음', '로그인할 일이 아님', 'start', 'login'],
  ['저장된 것 없음', '로그아웃이나 풀린 로그인', 'login', 'login'],
  ['저장된 것 없음', '아이디를 모름', 'login', 'login'],
  ['게스트', '로그인할 일이 아님', 'resume', 'resume'],
  ['게스트', '로그아웃이나 풀린 로그인', 'login', 'login'],
  ['게스트', '아이디를 모름', 'login', 'login'],
  ['가입한 캐릭터', '로그인할 일이 아님', 'resume', 'resume'],
  ['가입한 캐릭터', '로그아웃이나 풀린 로그인', 'login', 'login'],
  ['가입한 캐릭터', '아이디를 모름', 'login', 'login'],
];

describe('맨 먼저 보여 줄 화면', () => {
  it('표에 빠진 경우가 없다', () => {
    const pairs = new Set(TABLE.map(([saved, why]) => `${saved} ${why}`));
    expect(pairs.size).toBe(Object.keys(SAVED).length * Object.keys(CAME_BACK).length);
    expect(TABLE).toHaveLength(pairs.size);
  });

  it.each(TABLE)('%s, %s: 가입이 열렸으면 %s, 닫혔으면 %s', (saved, why, open, closed) => {
    const state = { saved: SAVED[saved], loginAs: CAME_BACK[why], touchOnly: false };
    expect(firstScreen({ ...state, signupsOpen: true })).toBe(open);
    expect(firstScreen({ ...state, signupsOpen: false })).toBe(closed);
  });

  it('터치만 되는 기기에는 이어 할 것도 로그인할 것도 없을 때만 PC에서 열라고 한다', () => {
    for (const [saved, why, open, closed] of TABLE) {
      const state = { saved: SAVED[saved], loginAs: CAME_BACK[why], touchOnly: true };
      const first = saved === '저장된 것 없음' && why === '로그인할 일이 아님';
      expect(firstScreen({ ...state, signupsOpen: true })).toBe(first ? 'touch' : open);
      expect(firstScreen({ ...state, signupsOpen: false })).toBe(first ? 'touch' : closed);
    }
  });
});
