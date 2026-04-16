import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Account } from './account';
import { type SavedCharacter, loadCharacter, parse, saveCharacter } from './saved-character';

const guest: SavedCharacter = { token: 'old', name: '나그네', weapon: 1, look: 5, worn: null, account: null };
/** 카타나를 들고 무명옷을 입었다. */
const KATANA = { weapon: 8, armor: 55, accessory: 0 };
const credentials = { id: 'wanderer', password: 'long enough' };

function answer(status: number, body: object | null): Response {
  return new Response(body && JSON.stringify(body), { status });
}

describe('Account', () => {
  const fetchMock = vi.fn<typeof fetch>();
  const sent = () => {
    const [url, init] = fetchMock.mock.calls.at(-1)!;
    return {
      path: new URL(String(url)).pathname,
      bearer: new Headers(init!.headers).get('authorization'),
      body: JSON.parse(String(init!.body)) as unknown,
    };
  };

  beforeEach(() => {
    const kept = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => kept.set(key, value),
      removeItem: (key: string) => kept.delete(key),
    });
    vi.stubGlobal('fetch', fetchMock);
    saveCharacter(guest);
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.clearAllMocks();
  });

  it('가입하면 하던 캐릭터의 토큰만 새것으로 바뀐다', async () => {
    fetchMock.mockResolvedValue(answer(200, { token: 'new', name: '나그네' }));
    const account = new Account(guest);
    await account.register(credentials);
    expect(sent()).toEqual({ path: '/api/register', bearer: 'Bearer old', body: credentials });
    expect(account).toMatchObject({ guest: false, id: 'wanderer' });
    expect(account.freshToken()).toBe('new');
    expect(loadCharacter()).toEqual({ ...guest, token: 'new', account: 'wanderer' });
  });

  it('가입에 실패하면 아무것도 바꾸지 않고 서버의 문구를 던진다', async () => {
    fetchMock.mockResolvedValue(answer(409, { error: 'id_taken', message: '이미 쓰고 있는 아이디입니다.' }));
    const account = new Account(guest);
    await expect(account.register(credentials)).rejects.toMatchObject({
      code: 'id_taken',
      message: '이미 쓰고 있는 아이디입니다.',
    });
    expect(account.guest).toBe(true);
    expect(account.freshToken()).toBe('old');
    expect(loadCharacter()).toEqual(guest);
  });

  it('비밀번호를 바꾼 뒤에는 새 토큰으로 다음 요청을 보낸다', async () => {
    const account = new Account({ ...guest, account: 'wanderer' });
    fetchMock.mockResolvedValueOnce(answer(200, { token: 'newer' }));
    await account.changePassword('long enough', 'even longer');
    expect(sent().body).toEqual({ old: 'long enough', new: 'even longer' });
    fetchMock.mockResolvedValueOnce(answer(204, null));
    await account.withdraw('even longer');
    expect(sent()).toMatchObject({ path: '/api/withdraw', bearer: 'Bearer newer' });
    expect(loadCharacter()).toBeNull();
  });

  it('서버에 닿지 못해도 로그아웃하면 이 브라우저에서는 지운다', async () => {
    fetchMock.mockRejectedValue(new TypeError('offline'));
    await new Account(guest).logout();
    expect(loadCharacter()).toBeNull();
  });

  it('탈퇴에 실패하면 캐릭터를 지우지 않는다', async () => {
    fetchMock.mockResolvedValue(answer(401, { error: 'wrong_login', message: '틀렸습니다.' }));
    await expect(new Account(guest).withdraw('x')).rejects.toThrow('틀렸습니다.');
    expect(loadCharacter()).toEqual(guest);
  });

  it('다른 탭에서 만든 캐릭터는 덮어쓰지도 지우지도 않는다', () => {
    const other: SavedCharacter = {
      token: 'other', name: '다른이', weapon: 2, look: null, worn: null, account: null,
    };
    const account = new Account(guest);
    saveCharacter(other);
    account.carry(2, KATANA);
    account.forget();
    expect(loadCharacter()).toEqual(other);
  });

  it('같은 캐릭터가 다른 탭에서 가입했으면 저장된 토큰과 아이디를 쓴다', () => {
    const account = new Account(guest);
    const registered: SavedCharacter = { ...guest, token: 'new', account: 'wanderer' };
    saveCharacter(registered);
    expect(account.freshToken()).toBe('new');
    expect(account).toMatchObject({ guest: false, id: 'wanderer' });
    // 이제 이 탭의 것이므로 로그아웃하면 저장소에서도 지운다.
    account.forget();
    expect(loadCharacter()).toBeNull();
    expect(account.freshToken()).toBe('new');
  });

  it('저장소에 다른 캐릭터가 있으면 쓰던 토큰을 그대로 쓴다', () => {
    const account = new Account(guest);
    saveCharacter({ ...guest, token: 'other', name: '다른이', account: 'other_id' });
    expect(account.freshToken()).toBe('old');
    expect(account).toMatchObject({ guest: true, id: null });
  });

  it('손에 든 무기나 낀 것이 바뀌면 적어 둔다', () => {
    const account = new Account(guest);
    account.carry(2, KATANA);
    expect(loadCharacter()).toEqual({ ...guest, weapon: 2, worn: KATANA });
    // 같은 종류의 무기여도 낀 것이 다르면 다시 적는다.
    account.carry(2, { ...KATANA, accessory: 61 });
    expect(loadCharacter()?.worn).toEqual({ ...KATANA, accessory: 61 });
  });

  it('모습이 바뀌면 적어 둔다. 낀 것은 그대로다', () => {
    const account = new Account(guest);
    account.carry(2, KATANA);
    account.wear(21);
    expect(loadCharacter()).toEqual({ ...guest, weapon: 2, worn: KATANA, look: 21 });
  });
});

describe('저장한 캐릭터 읽기', () => {
  it('토큰과 이름만 있으면 이어 할 수 있다', () => {
    expect(parse('{"token":"t","name":"나그네","job":0}')).toEqual({
      token: 't', name: '나그네', weapon: null, look: null, worn: null, account: null,
    });
  });

  it('모습은 숫자일 때만 읽는다', () => {
    expect(parse('{"token":"t","name":"나그네","look":21}')?.look).toBe(21);
    expect(parse('{"token":"t","name":"나그네","look":"21"}')?.look).toBeNull();
  });

  it('낀 것은 셋이 다 숫자일 때만 읽는다', () => {
    const saved = (worn: unknown) => parse(JSON.stringify({ token: 't', name: '나그네', worn }))?.worn;
    expect(saved(KATANA)).toEqual(KATANA);
    expect(saved({ weapon: 8 })).toBeNull();
    expect(saved('8/55/0')).toBeNull();
  });

  it.each([null, '', 'null', '{', '[]', '{"token":1,"name":"a"}', '{"name":"a"}'])(
    '%j은 캐릭터가 아니다',
    (text) => expect(parse(text)).toBeNull(),
  );
});
