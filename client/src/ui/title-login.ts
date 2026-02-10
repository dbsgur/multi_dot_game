import { login } from '../net/api';
import type { SavedCharacter } from '../saved-character';
import { CredentialFields, submitting } from './account-form';
import { h, setText } from './dom';
import type { TitlePart } from './title-start';

export function loginForm(
  error: HTMLElement,
  finish: (character: SavedCharacter) => void,
): TitlePart {
  const fields = new CredentialFields('login');
  const submit = h('button', { className: 'button primary', type: 'submit' }, '로그인');
  const form = h(
    'form',
    { className: 'title-form', noValidate: true, attrs: { 'aria-label': '로그인' } },
    ...fields.elements,
    h('div', { className: 'title-submit' }, error, submit),
  );
  form.onsubmit = (event) => {
    event.preventDefault();
    void submitting(submit, (why) => setText(error, why), async () => {
      const why = fields.check();
      if (why) throw new Error(why);
      const { id } = fields.value;
      const { token, name } = await login(fields.value);
      finish({ token, name, weapon: null, account: id });
    });
  };
  return { element: form, focus: () => fields.focus() };
}
