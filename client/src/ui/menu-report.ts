import { ReportReason } from '../net/protocol';
import { h } from './dom';
import { OFFLINE_TEXT } from './menu-context';
import { GameWindow } from './menu-window';

const MAX_TEXT = 100;
const REASONS = [
  [ReportReason.Abuse, '욕설'],
  [ReportReason.Spam, '도배'],
  [ReportReason.Cheating, '부정행위'],
  [ReportReason.Other, '기타'],
] as const;

export class ReportWindow extends GameWindow {
  private name = '';

  constructor(
    /** 보내지 못했으면 false. 받아들였는지는 서버가 대화창으로 답한다. */
    private readonly send: (name: string, reason: number, text: string) => boolean,
    onClose: () => void,
  ) {
    super('report', '신고', onClose);
  }

  openFor(name: string): void {
    this.name = name;
    this.open();
    this.body.querySelector('input')?.focus();
  }

  refresh(force = false): void {
    if (!force) return;
    const text = h('textarea', {
      id: 'report-text',
      name: 'text',
      maxLength: MAX_TEXT,
      rows: 3,
      placeholder: '무슨 일이 있었는지 적어 주세요 (안 적어도 됩니다)',
    });
    const form = h(
      'form',
      { className: 'account-form', attrs: { 'aria-label': `${this.name} 신고` } },
      h('p', {}, h('strong', {}, this.name), ' 님을 신고합니다. 최근에 한 말 10줄이 함께 전해집니다.'),
      h(
        'fieldset',
        { className: 'choices' },
        h('legend', { className: 'field-label' }, '이유'),
        ...REASONS.map(([value, label], index) =>
          h(
            'label',
            {},
            h('input', {
              type: 'radio', name: 'reason', value: String(value), defaultChecked: index === 0,
            }),
            h('span', {}, label),
          ),
        ),
      ),
      h('div', { className: 'field' }, h('label', { className: 'field-label', htmlFor: 'report-text' }, '설명'), text),
      h('button', { className: 'button primary', type: 'submit' }, '신고하기'),
    );
    form.onsubmit = (event) => {
      event.preventDefault();
      const reason = Number(new FormData(form).get('reason'));
      // 줄을 바꿔 적어도 한 줄로 저장된다.
      const words = text.value.trim().replace(/\s+/g, ' ');
      if (this.send(this.name, reason, words)) this.close();
      else this.say(OFFLINE_TEXT, 'bad');
    };
    this.render(form);
  }
}
