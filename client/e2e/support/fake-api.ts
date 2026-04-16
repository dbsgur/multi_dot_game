import type { Page, Route } from '@playwright/test';
import { isValidLook } from '../../src/game/look';
import { PROTOCOL_VERSION } from '../../src/net/protocol';
import { map } from './walker';

/** 토큰으로 찾는 캐릭터. 가입하면 `id`와 `password`가 생긴다. */
export interface Account {
  token: string;
  name: string;
  weapon: number;
  /** 만들 때 고른 모습. */
  look: number;
  id: string | null;
  password: string | null;
}

interface Body {
  id?: string;
  password?: string;
  old?: string;
  new?: string;
  nickname?: string;
  weapon?: number;
  look?: number;
}

const HEADERS = {
  'access-control-allow-origin': '*',
  'access-control-allow-headers': '*, authorization, content-type',
  'access-control-allow-methods': '*',
};
const MESSAGES = {
  banned_nickname: '쓸 수 없는 닉네임입니다.',
  reserved_nickname: '운영자로 오해할 수 있는 닉네임입니다. 다른 닉네임을 써 주세요.',
  nickname_taken: '이미 쓰고 있는 닉네임입니다.',
  invalid_id: '아이디는 영문 소문자, 숫자, _로 4~16자입니다.',
  id_taken: '이미 쓰고 있는 아이디입니다.',
  invalid_password: '비밀번호는 8~64자입니다.',
  same_as_id: '비밀번호는 아이디와 달라야 합니다.',
  wrong_login: '아이디나 비밀번호가 맞지 않습니다.',
  already_registered: '이미 가입한 캐릭터입니다.',
  unauthorized: '다시 로그인해 주세요.',
  invalid_look: '고를 수 없는 겉모습입니다.',
  bad_request: '잘못된 요청입니다.',
} as const;

class Refused extends Error {
  constructor(
    readonly status: number,
    readonly code: keyof typeof MESSAGES,
  ) {
    super(code);
  }
}

/** 가짜 HTTP API. 계약에 적힌 요청과 오류 코드를 흉내 낸다. */
export class FakeApi {
  readonly accounts: Account[] = [];
  /** 끊긴 상황을 만들 때 켠다. */
  down = false;
  signupsOpen = true;
  private made = 0;

  constructor(
    private readonly online: () => number,
    /** 탈퇴한 캐릭터의 접속을 끊는다. */
    private readonly onWithdraw: (name: string) => void,
  ) {}

  async attach(page: Page): Promise<void> {
    await page.route('**/api/*', (route) => this.answer(route));
  }

  find(token: string): Account | undefined {
    return this.accounts.find((account) => account.token === token);
  }

  /** 화면을 거치지 않고 캐릭터를 만든다. */
  create(name: string, weapon: number, look = 0): Account {
    const account = { token: this.newToken(), name, weapon, look, id: null, password: null };
    this.accounts.push(account);
    return account;
  }

  private async answer(route: Route): Promise<void> {
    if (this.down) return route.abort();
    const request = route.request();
    if (request.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: HEADERS });
    const path = new URL(request.url()).pathname.replace(/^.*\/api\//, '');
    const token = request.headers()['authorization']?.replace(/^Bearer /, '');
    try {
      const body = request.method() === 'GET' ? {} : ((request.postDataJSON() ?? {}) as Body);
      const json = this.run(path, body, token);
      if (json === null) return await route.fulfill({ status: 204, headers: HEADERS });
      return await route.fulfill({ headers: HEADERS, json });
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      const { status, code } = error;
      const json = { error: code, message: MESSAGES[code] };
      return route.fulfill({ status, headers: HEADERS, json });
    }
  }

  private run(path: string, body: Body, token: string | undefined): object | null {
    const mine = token === undefined ? undefined : this.find(token);
    switch (path) {
      case 'info':
        return {
          protocol: PROTOCOL_VERSION, map_hash: map.hash, online: this.online(),
          signups_open: this.signupsOpen, wt: null,
        };
      case 'guest':
        return this.signUp(body);
      case 'register': {
        if (token !== undefined && !mine) throw new Refused(401, 'unauthorized');
        if (mine?.id) throw new Refused(409, 'already_registered');
        const id = this.checkId(body);
        const password = checkPassword(body.password, id);
        const account = mine ?? this.find(this.signUp(body).token)!;
        Object.assign(account, { id, password, token: this.newToken() });
        return { token: account.token, name: account.name };
      }
      case 'login': {
        const id = body.id?.toLowerCase();
        const account = this.accounts.find((one) => one.id !== null && one.id === id);
        if (!account || account.password !== body.password) throw new Refused(401, 'wrong_login');
        account.token = this.newToken();
        return { token: account.token, name: account.name };
      }
      case 'logout':
        if (!mine) throw new Refused(401, 'unauthorized');
        mine.token = '';
        return null;
      case 'password':
        if (!mine?.id) throw new Refused(401, 'unauthorized');
        if (mine.password !== body.old) throw new Refused(401, 'wrong_login');
        mine.password = checkPassword(body.new, mine.id);
        mine.token = this.newToken();
        return { token: mine.token };
      case 'withdraw':
        if (!mine?.id) throw new Refused(401, 'unauthorized');
        if (mine.password !== body.password) throw new Refused(401, 'wrong_login');
        this.accounts.splice(this.accounts.indexOf(mine), 1);
        this.onWithdraw(mine.name);
        return null;
      default:
        throw new Refused(400, 'bad_request');
    }
  }

  private signUp({ nickname, weapon, look = 0 }: Body): { token: string; name: string } {
    if (nickname === undefined || !weapon) throw new Refused(400, 'bad_request');
    if (!isValidLook(look)) throw new Refused(400, 'invalid_look');
    if (nickname === '운영자') throw new Refused(400, 'reserved_nickname');
    if (this.accounts.some(({ name }) => name === nickname)) throw new Refused(409, 'nickname_taken');
    const { token, name } = this.create(nickname, weapon, look);
    return { token, name };
  }

  private checkId({ id = '' }: Body): string {
    const lower = id.toLowerCase();
    if (!/^[a-z0-9_]{4,16}$/.test(lower)) throw new Refused(400, 'invalid_id');
    if (this.accounts.some((account) => account.id === lower)) throw new Refused(409, 'id_taken');
    return lower;
  }

  private newToken(): string {
    return `token-${this.made++}`;
  }
}

function checkPassword(password = '', id: string): string {
  if (password.length < 8 || password.length > 64) throw new Refused(400, 'invalid_password');
  if (password === id) throw new Refused(400, 'same_as_id');
  return password;
}
