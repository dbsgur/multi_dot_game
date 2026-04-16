import { login } from '../net/api';
import { CredentialFields, submitting } from './account-form';
import { h, setText } from './dom';
import { GuestGuard } from './title-guest';
import type { TitleHost, TitlePart } from './title-start';

/** `id`는 미리 채워 둘 아이디. */
export function loginForm({ error, links, enter, resume }: TitleHost, id: string): TitlePart {
  const fields = new CredentialFields('login', id);
  const submit = h('button', { className: 'button primary', type: 'submit' }, '로그인');
  const guard = new GuestGuard(submit, '로그인', resume);
  const form = h(
    'form',
    { className: 'title-form', noValidate: true, attrs: { 'aria-label': '로그인' } },
    ...fields.elements,
    h('div', { className: 'title-submit' }, error, guard.element, submit),
    links,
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
        enter({ token, name, weapon: null, look: null, worn: null, account: credentials.id });
      } catch (error) {
        fields.focus();
        throw error;
      }
    });
  };
  return { element: form, focus: () => fields.focus() };
}
