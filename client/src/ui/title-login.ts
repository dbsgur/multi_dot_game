import { login } from '../net/api';
import type { SavedCharacter } from '../saved-character';
import { CredentialFields, submitting } from './account-form';
import { h, setText } from './dom';
import { GuestGuard } from './title-guest';
import type { TitlePart } from './title-start';

export function loginForm(
  error: HTMLElement,
  loggedIn: (character: SavedCharacter) => void,
  resume: (character: SavedCharacter) => void,
  /** 미리 채워 둘 아이디. */
  id: string,
): TitlePart {
  const fields = new CredentialFields('login', id);
  const submit = h('button', { className: 'button primary', type: 'submit' }, '로그인');
  const guard = new GuestGuard(submit, '로그인', resume);
  const form = h(
    'form',
    { className: 'title-form', noValidate: true, attrs: { 'aria-label': '로그인' } },
    ...fields.elements,
    h('div', { className: 'title-submit' }, error, guard.element, submit),
  );
  form.onsubmit = (event) => {
    event.preventDefault();
    void submitting(submit, (why) => setText(error, why), async () => {
      const why = fields.check();
      if (why) throw new Error(why);
      if (guard.stops()) return;
      const credentials = fields.value;
      try {
        const { token, name } = await login(credentials);
        loggedIn({ token, name, weapon: null, account: credentials.id });
      } catch (error) {
        fields.focus();
        throw error;
      }
    });
  };
  return { element: form, focus: () => fields.focus() };
}
