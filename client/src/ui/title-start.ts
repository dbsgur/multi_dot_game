import {
  ApiError,
  type NewCharacter,
  type Session,
  createGuest,
  registerNew,
} from '../net/api';
import type { Sheet } from '../render/sheet';
import { starterGear } from '../game/worn';
import type { SavedCharacter } from '../saved-character';
import { CredentialFields, submitting } from './account-form';
import { h, setText } from './dom';
import { randomLook } from '../game/look';
import { LookPicker } from './look-picker';
import { GuestGuard } from './title-guest';
import { WeaponPicker } from './title-weapons';

const MAX_NICKNAME = 8;
const NICKNAME_ERRORS = new Set([
  'invalid_nickname', 'banned_nickname', 'reserved_nickname', 'nickname_taken',
]);

/** 제목 화면의 한 장면. */
export interface TitlePart {
  element: HTMLElement;
  focus(): void;
}

/** 처음 화면이 장면에 빌려주는 것. */
export interface TitleHost {
  /** 잘못된 것을 알릴 줄. 단추와 함께 움직여야 늘 보인다. */
  error: HTMLElement;
  /** 단추 바로 아래에 두는, 다른 장면으로 가는 링크. */
  links: HTMLElement;
  /** 새로 만들었거나 로그인한 캐릭터를 저장하고 시작한다. */
  enter(character: SavedCharacter): void;
  /** 이미 저장된 캐릭터로 시작한다. */
  resume(character: SavedCharacter): void;
}

/** 닉네임만 적으면 시작한다. 모습과 무기는 골라 둔 것이 있어 그대로 두어도 된다. 가입은 접어 두고, 펴면 아이디까지 만들고 시작한다. */
export function startForm(sheet: Sheet, { error, links, enter, resume }: TitleHost): TitlePart {
  const nickname = h('input', {
    id: 'nickname',
    name: 'nickname',
    type: 'text',
    className: 'field-input',
    maxLength: MAX_NICKNAME,
    placeholder: '한글, 영문, 숫자 2~8자',
    required: true,
    autocomplete: 'off',
    spellcheck: false,
    attrs: { 'aria-describedby': 'nickname-error' },
  });
  const nicknameError = h('p', {
    id: 'nickname-error',
    className: 'title-error',
    attrs: { role: 'alert' },
  });
  const refuseNickname = (why: string) => {
    setText(nicknameError, why);
    nickname.focus();
  };
  // 처음부터 저마다 다른 모습이게 아무 모습이나 골라 둔다.
  const first = randomLook();
  // 모습은 무기를 든 그림에, 무기는 모습의 미리 보기에 바로 비친다.
  let looks: LookPicker | null = null;
  const weapons = new WeaponPicker(sheet, () => looks?.value ?? first, () => looks?.refresh());
  looks = new LookPicker(first, () => starterGear(weapons.value), () => weapons.repaint());
  const picked = looks;
  const start = h('button', { className: 'button primary', type: 'submit' }, '시작');
  const guard = new GuestGuard(start, '새로 시작', resume);
  const note = h('p', { className: 'title-note' });
  const account = h('div', { className: 'title-account', id: 'title-account', hidden: true });
  const toggle = h('button', {
    className: 'fold',
    type: 'button',
    attrs: { 'aria-controls': 'title-account' },
  });
  // 접어 두면 비밀번호 관리자가 닉네임 칸을 아이디로 여기지 않게 칸을 아예 두지 않는다.
  let credentials: CredentialFields | null = null;
  const setRegistering = (registering: boolean) => {
    credentials = registering ? new CredentialFields('register') : null;
    account.hidden = !registering;
    account.replaceChildren(...(credentials?.elements ?? []));
    toggle.setAttribute('aria-expanded', String(registering));
    toggle.textContent = registering ? '아이디는 나중에 만들기' : '아이디도 지금 만들기';
    start.textContent = registering ? '가입하고 시작' : '시작';
    note.textContent = registering
      ? '다음부터 어디서나 아이디로 로그인해 이어 할 수 있습니다.'
      : '이 브라우저에서만 이어집니다. 가입하면 어디서나 이어 할 수 있습니다.';
  };
  setRegistering(false);
  toggle.onclick = () => {
    setRegistering(credentials === null);
    credentials?.focus();
  };

  const form = h(
    'form',
    { className: 'title-form', noValidate: true, attrs: { 'aria-label': '새 캐릭터' } },
    h(
      'div',
      { className: 'field' },
      h(
        'div',
        { className: 'nickname-head' },
        h('label', { className: 'field-label', htmlFor: 'nickname' }, '닉네임'),
        nicknameError,
      ),
      nickname,
    ),
    h(
      'div',
      { className: 'title-make' },
      h(
        'fieldset',
        { className: 'looks' },
        h(
          'legend',
          { className: 'field-label' },
          '겉모습 ',
          h('span', { className: 'dim' }, '게임 안에서 언제든 바꿀 수 있습니다'),
        ),
        picked.element,
      ),
      weapons.element,
    ),
    account,
    h('div', { className: 'title-submit' }, error, guard.element, start),
    links,
    note,
    toggle,
  );
  form.onsubmit = (event) => {
    event.preventDefault();
    void submitting(start, (why) => setText(error, why), async () => {
      setText(nicknameError, '');
      const character: NewCharacter = {
        nickname: nickname.value.trim(), weapon: weapons.value, look: picked.value,
      };
      if (character.nickname === '') return refuseNickname('닉네임을 입력해 주세요.');
      const why = credentials?.check();
      if (why) throw new Error(why);
      if (guard.stops()) return;
      const chosen = credentials?.value ?? null;
      let session: Session;
      try {
        session = await (chosen ? registerNew(chosen, character) : createGuest(character));
      } catch (error) {
        if (error instanceof ApiError && NICKNAME_ERRORS.has(error.code ?? '')) {
          return refuseNickname(error.message);
        }
        (credentials ?? nickname).focus();
        throw error;
      }
      const worn = starterGear(character.weapon);
      enter({ ...session, weapon: character.weapon, look: character.look, worn, account: chosen?.id ?? null });
    });
  };
  return { element: form, focus: () => nickname.focus() };
}
