import type { Credentials } from '../net/api';
import { h } from './dom';

/** `docs/accounts.md`의 규칙. 서버가 다시 검사하므로 여기서는 입력을 돕기만 한다. */
const ID_PATTERN = /^[a-z0-9_]{4,16}$/;
const MIN_PASSWORD = 8;
const MAX_PASSWORD = 64;

export const FORGOT_TEXT = '비밀번호를 잊으면 초대해 준 사람이나 운영자에게 말하세요.';
const REUSE_TEXT = '다른 곳에서 쓰는 비밀번호는 쓰지 마세요.';

let made = 0;

/** 이름이 붙은 입력칸 하나. */
export function field(
  label: string,
  props: { type?: string; name: string; autocomplete: AutoFill; hint?: string; maxLength?: number },
): { element: HTMLElement; input: HTMLInputElement } {
  const id = `field-${props.name}-${made++}`;
  const { hint, type = 'text', name, autocomplete, maxLength } = props;
  const input = h('input', {
    id,
    name,
    type,
    autocomplete,
    required: true,
    spellcheck: false,
    className: 'field-input',
    ...(maxLength === undefined ? {} : { maxLength }),
    attrs: { autocapitalize: 'none', ...(hint ? { 'aria-describedby': `${id}-hint` } : {}) },
  });
  const element = h(
    'div',
    { className: 'field' },
    h('label', { className: 'field-label', htmlFor: id }, label),
    type === 'password' ? h('div', { className: 'field-secret' }, input, revealButton(input, label)) : input,
    ...(hint ? [h('p', { id: `${id}-hint`, className: 'field-hint' }, hint)] : []),
  );
  return { element, input };
}

/** 쓴 비밀번호를 눈으로 확인하는 단추. 보내면 다시 가린다. */
function revealButton(input: HTMLInputElement, label: string): HTMLButtonElement {
  const button = h('button', { className: 'field-reveal', type: 'button' });
  const reveal = (shown: boolean) => {
    const text = shown ? '가리기' : '보기';
    input.type = shown ? 'text' : 'password';
    button.textContent = text;
    button.setAttribute('aria-label', `${label} ${text}`);
  };
  reveal(false);
  button.onclick = () => {
    const shown = input.type === 'password';
    const { selectionStart, selectionEnd } = input;
    reveal(shown);
    // 종류를 바꾸면 쓰던 자리가 맨 앞으로 간다.
    input.setSelectionRange(selectionStart, selectionEnd);
    if (shown) input.form?.addEventListener('submit', () => reveal(false), { once: true });
  };
  // 쓰던 칸에서 초점을 뺏지 않는다.
  button.onmousedown = (event) => event.preventDefault();
  return button;
}

/** 아이디와 비밀번호 두 칸. */
export class CredentialFields {
  readonly elements: HTMLElement[];
  private readonly id;
  private readonly password;

  constructor(
    private readonly purpose: 'login' | 'register',
    id = '',
  ) {
    const registering = purpose === 'register';
    this.id = field('아이디', {
      name: 'username',
      autocomplete: 'username',
      ...(registering ? { hint: '영문 소문자, 숫자, _로 4~16자' } : {}),
    });
    this.id.input.value = id;
    this.password = field('비밀번호', {
      type: 'password',
      name: 'password',
      autocomplete: registering ? 'new-password' : 'current-password',
      ...(registering ? { hint: '8~64자. 아이디와 달라야 합니다' } : {}),
    });
    this.elements = [
      this.id.element,
      this.password.element,
      h('p', { className: 'field-hint' }, registering ? `${FORGOT_TEXT} ${REUSE_TEXT}` : FORGOT_TEXT),
    ];
  }

  get value(): Credentials {
    return { id: this.id.input.value.trim().toLowerCase(), password: this.password.input.value };
  }

  /** 로그인할 아이디가 이미 있으면 비밀번호부터 쓴다. */
  focus(): void {
    const { input } = this.purpose === 'login' && this.value.id !== '' ? this.password : this.id;
    input.focus();
  }

  /** 고칠 칸으로 옮기고 이유를 돌려준다. 보내도 되면 null. */
  check(): string | null {
    const { id, password } = this.value;
    if (this.purpose === 'login') {
      if (id === '') return this.refuse(this.id.input, '아이디를 입력해 주세요.');
      if (password === '') return this.refuse(this.password.input, '비밀번호를 입력해 주세요.');
      return null;
    }
    if (!ID_PATTERN.test(id)) {
      return this.refuse(this.id.input, '아이디는 영문 소문자, 숫자, _로 4~16자여야 합니다.');
    }
    const why = passwordProblem(password, id);
    return why && this.refuse(this.password.input, why);
  }

  private refuse(input: HTMLInputElement, why: string): string {
    input.focus();
    return why;
  }
}

export function passwordProblem(password: string, id: string | null): string | null {
  const { length } = [...password];
  if (length < MIN_PASSWORD || length > MAX_PASSWORD) {
    return `비밀번호는 ${MIN_PASSWORD}~${MAX_PASSWORD}자여야 합니다.`;
  }
  return password.toLowerCase() === id ? '비밀번호는 아이디와 달라야 합니다.' : null;
}

/** 보내는 동안 단추를 잠그고, 안 되면 서버의 문구를 그대로 알린다. */
export async function submitting(
  button: HTMLButtonElement,
  onError: (message: string) => void,
  run: () => Promise<void>,
): Promise<void> {
  if (button.disabled) return;
  onError('');
  button.disabled = true;
  try {
    await run();
  } catch (reason) {
    onError((reason as Error).message);
  } finally {
    button.disabled = false;
  }
}
