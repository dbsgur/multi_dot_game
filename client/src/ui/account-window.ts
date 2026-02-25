import { ApiError, type Credentials } from '../net/api';
import { CredentialFields, field, passwordProblem, submitting } from './account-form';
import { h, setText } from './dom';
import { GameWindow } from './menu-window';

/** 계정에 하는 일. 안 되면 화면에 그대로 보일 문구를 담아 던진다. */
export interface AccountActions {
  register(credentials: Credentials): Promise<void>;
  changePassword(old: string, next: string): Promise<void>;
  logout(): Promise<void>;
  withdraw(password: string): Promise<void>;
  /** 캐릭터를 두고 처음 화면으로 간다. */
  leave(): void;
  showBlocked(): void;
}

export interface AccountState {
  name: string;
  guest: boolean;
  /** 가입한 아이디. 이 브라우저가 모르면 null. */
  account: string | null;
  blocked: number;
}

type Section = 'password' | 'withdraw';

/** 내 계정. 게스트에게는 가입을, 가입한 사람에게는 비밀번호와 탈퇴를 보여 준다. */
export class AccountWindow extends GameWindow {
  private opened: Section | null = null;
  private drawn = '';

  constructor(
    private readonly state: () => AccountState,
    private readonly actions: AccountActions,
    onClose: () => void,
  ) {
    super('account', '내 계정', onClose);
  }

  override open(): void {
    this.opened = null;
    super.open();
  }

  refresh(force = false): void {
    const state = this.state();
    const drawn = JSON.stringify(state);
    // 쓰던 비밀번호가 지워지지 않게, 계정이 바뀌었을 때만 다시 그린다.
    if (!force && drawn === this.drawn) return;
    this.drawn = drawn;
    this.render(
      ...(state.guest ? this.guestPart(state) : this.memberPart(state)),
      h(
        'div',
        { className: 'window-actions spread' },
        this.button('차단한 사람', `(${state.blocked})`, this.actions.showBlocked),
        this.button('처음 화면으로', '', this.actions.leave),
      ),
    );
  }

  private guestPart({ name }: AccountState): Node[] {
    const fields = new CredentialFields('register');
    const submit = h('button', { className: 'button primary', type: 'submit' }, '가입하기');
    const form = this.form('가입', submit, fields.elements, async () => {
      const why = fields.check();
      if (why) throw new Error(why);
      await this.actions.register(fields.value);
      this.refresh(true);
      this.say('가입했습니다. 이제 다른 컴퓨터에서도 아이디로 이어 할 수 있습니다.', 'good');
    });
    return [
      h('p', {}, h('strong', {}, name), ' 게스트로 하고 있습니다.'),
      h(
        'p',
        { className: 'dim' },
        '지금은 이 브라우저에서만 이어집니다. 가입하면 이 캐릭터 그대로 어디서나 이어 할 수 있습니다.',
      ),
      form,
    ];
  }

  private memberPart({ name, account }: AccountState): Node[] {
    const logout = this.button('로그아웃', '', () => {
      void submitting(logout, (why) => this.say(why, 'bad'), this.actions.logout);
    });
    return [
      h('p', {}, h('strong', {}, name), account === null ? '' : ` 아이디 ${account}`),
      h('div', { className: 'window-actions' }, logout),
      this.fold('password', '비밀번호 바꾸기', () => this.passwordForm(account)),
      this.fold('withdraw', '탈퇴', () => this.withdrawForm(name, account)),
    ];
  }

  private passwordForm(account: string | null): HTMLFormElement {
    const old = field('지금 비밀번호', {
      type: 'password',
      name: 'old',
      autocomplete: 'current-password',
    });
    const next = field('새 비밀번호', {
      type: 'password',
      name: 'new',
      autocomplete: 'new-password',
      hint: '8~64자. 바꾸면 다른 기기는 모두 로그아웃됩니다',
    });
    const submit = h('button', { className: 'button primary', type: 'submit' }, '바꾸기');
    return this.form(
      '비밀번호 바꾸기',
      submit,
      [accountHint(account), old.element, next.element],
      async () => {
        if (old.input.value === '') throw focusing(old.input, '지금 비밀번호를 입력해 주세요.');
        const why = passwordProblem(next.input.value, account);
        if (why) throw focusing(next.input, why);
        await confirming(old.input, this.actions.changePassword(old.input.value, next.input.value));
        this.opened = null;
        this.refresh(true);
        this.say('비밀번호를 바꿨습니다.', 'good');
      },
    );
  }

  private withdrawForm(name: string, account: string | null): HTMLFormElement {
    const password = field('비밀번호 확인', {
      type: 'password',
      name: 'withdraw',
      autocomplete: 'current-password',
    });
    const submit = h('button', { className: 'button danger', type: 'submit' }, '캐릭터와 계정 지우기');
    return this.form(
      '탈퇴',
      submit,
      [
        h(
          'p',
          { className: 'bad' },
          `${name} 캐릭터의 레벨과 장비, 계정이 바로 지워지고 되돌릴 수 없습니다.`,
        ),
        accountHint(account),
        password.element,
      ],
      async () => {
        if (password.input.value === '') {
          throw focusing(password.input, '비밀번호를 입력해 주세요.');
        }
        await confirming(password.input, this.actions.withdraw(password.input.value));
      },
    );
  }

  private form(
    label: string,
    submit: HTMLButtonElement,
    children: Node[],
    run: () => Promise<void>,
  ): HTMLFormElement {
    const error = h('p', { className: 'account-error', attrs: { role: 'alert' } });
    const form = h(
      'form',
      { className: 'account-form', noValidate: true, attrs: { 'aria-label': label } },
      ...children,
      submit,
      error,
    );
    form.onsubmit = (event) => {
      event.preventDefault();
      this.say('');
      void submitting(submit, (why) => setText(error, why), run);
    };
    return form;
  }

  /** 눌러야 펴지는 자리. 자주 쓰지 않는 것이 먼저 눈에 띄지 않게 한다. */
  private fold(section: Section, title: string, content: () => HTMLElement): HTMLElement {
    const open = this.opened === section;
    const toggle = h(
      'button',
      {
        className: 'fold',
        type: 'button',
        attrs: { 'aria-expanded': String(open), 'data-key': `fold-${section}` },
      },
      title,
    );
    toggle.onclick = () => {
      this.opened = open ? null : section;
      this.say('');
      this.refresh(true);
    };
    return h('div', {}, toggle, ...(open ? [content()] : []));
  }

  private button(text: string, more: string, run: () => void): HTMLButtonElement {
    const button = h('button', { className: 'button plain', type: 'button' }, `${text} ${more}`.trim());
    button.onclick = run;
    return button;
  }
}

/** 비밀번호 관리자가 어느 계정의 것인지 알게 한다. */
function accountHint(account: string | null): HTMLInputElement {
  return h('input', {
    type: 'text',
    name: 'username',
    autocomplete: 'username',
    value: account ?? '',
    hidden: true,
    readOnly: true,
  });
}

/** 이미 로그인한 사람이라 틀릴 수 있는 것은 비밀번호뿐이다. */
async function confirming(input: HTMLInputElement, request: Promise<void>): Promise<void> {
  try {
    await request;
  } catch (error) {
    if (!(error instanceof ApiError) || error.code !== 'wrong_login') throw error;
    throw focusing(input, '지금 비밀번호가 맞지 않습니다.');
  }
}

function focusing(input: HTMLInputElement, why: string): Error {
  input.focus();
  return new Error(why);
}
