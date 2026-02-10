import {
  type Credentials,
  changePassword,
  logout,
  registerGuest,
  withdraw,
} from './net/api';
import { type SavedCharacter, forgetCharacter, updateCharacter } from './saved-character';

/**
 * 지금 하는 캐릭터의 토큰과 계정.
 * 가입하거나 비밀번호를 바꾸면 토큰이 바뀐다. 접속은 그대로 두고, 저장한 것과 다음 재접속에 쓸 것을 바꾼다.
 */
export class Account {
  /** 접속하면 서버가 알려 준다. */
  guest: boolean;

  constructor(
    private character: SavedCharacter,
    /** 다음에 접속할 때 쓸 토큰이 바뀌었다. */
    private readonly onToken: (token: string) => void,
  ) {
    this.guest = character.account === null;
  }

  get name(): string {
    return this.character.name;
  }

  /** 가입한 아이디. 게스트이거나 이 브라우저가 모르면 null. */
  get id(): string | null {
    return this.character.account;
  }

  async register(credentials: Credentials): Promise<void> {
    const { token } = await registerGuest(this.character.token, credentials);
    this.guest = false;
    this.change({ token, account: credentials.id });
  }

  async changePassword(old: string, next: string): Promise<void> {
    const { token } = await changePassword(this.character.token, old, next);
    this.change({ token });
  }

  /** 서버에 닿지 못해도 이 브라우저에서는 지운다. 남의 컴퓨터에 캐릭터를 두고 갈 수는 없다. */
  async logout(): Promise<void> {
    await logout(this.character.token).catch(() => {});
    this.forget();
  }

  async withdraw(password: string): Promise<void> {
    await withdraw(this.character.token, password);
    this.forget();
  }

  /** 손에 든 무기를 처음 화면의 그림에 쓰려고 적어 둔다. */
  carry(weapon: number): void {
    if (weapon !== this.character.weapon) this.change({ weapon });
  }

  forget(): void {
    forgetCharacter(this.character.token);
  }

  private change(change: Partial<SavedCharacter>): void {
    const { token } = this.character;
    this.character = { ...this.character, ...change };
    updateCharacter(token, this.character);
    if (this.character.token !== token) this.onToken(this.character.token);
  }
}
