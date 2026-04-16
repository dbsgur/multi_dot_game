import type { Worn } from './game/worn';
import {
  type Credentials,
  changePassword,
  logout,
  registerGuest,
  withdraw,
} from './net/api';
import {
  type SavedCharacter,
  forgetCharacter,
  loadCharacter,
  updateCharacter,
} from './saved-character';

/**
 * 지금 하는 캐릭터의 토큰과 계정.
 * 가입하거나 비밀번호를 바꾸면 토큰이 바뀐다. 접속은 그대로이고, 다음에 접속할 때 새 토큰을 쓴다.
 */
export class Account {
  /** 접속하면 서버가 알려 준다. */
  guest: boolean;

  constructor(private character: SavedCharacter) {
    this.guest = character.account === null;
  }

  get name(): string {
    return this.character.name;
  }

  /** 가입한 아이디. 게스트이거나 이 브라우저가 모르면 null. */
  get id(): string | null {
    return this.character.account;
  }

  /** 접속할 때 쓸 토큰. 다른 탭에서 가입하거나 비밀번호를 바꿨으면 저장된 것이 새것이다. */
  freshToken(): string {
    const saved = loadCharacter();
    // 닉네임은 겹치지 않으므로 이름이 같으면 같은 캐릭터다.
    if (saved?.name === this.character.name && saved.token !== this.character.token) {
      this.character = saved;
      this.guest = saved.account === null;
    }
    return this.character.token;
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

  /** 손에 든 무기의 종류와 끼고 있는 것을 처음 화면의 그림에 쓰려고 적어 둔다. */
  carry(weapon: number, { weapon: held, armor, accessory }: Worn): void {
    const { worn } = this.character;
    const same = worn?.weapon === held && worn?.armor === armor && worn?.accessory === accessory;
    if (weapon !== this.character.weapon || !same) this.change({ weapon, worn: { weapon: held, armor, accessory } });
  }

  /** 내 모습도 처음 화면의 그림에 쓰려고 적어 둔다. */
  wear(look: number): void {
    if (look !== this.character.look) this.change({ look });
  }

  forget(): void {
    forgetCharacter(this.character.token);
  }

  private change(change: Partial<SavedCharacter>): void {
    const { token } = this.character;
    this.character = { ...this.character, ...change };
    updateCharacter(token, this.character);
  }
}
