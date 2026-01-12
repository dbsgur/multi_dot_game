import { MAX_CHAT_CHARS } from '../net/protocol';
import { h } from './dom';

const MAX_LINES = 100;

export type ChatTone = 'say' | 'mine' | 'system' | 'notice';

export class ChatBox {
  readonly element: HTMLElement;
  private readonly log = h('ol', {
    className: 'chat-log',
    tabIndex: 0,
    attrs: { role: 'log', 'aria-label': '대화' },
  });
  private readonly input = h('input', {
    className: 'chat-input',
    type: 'text',
    maxLength: MAX_CHAT_CHARS,
    placeholder: 'Enter를 눌러 대화',
    autocomplete: 'off',
    spellcheck: false,
    attrs: { 'aria-label': '대화 입력', enterkeyhint: 'send' },
  });

  private lastSent = '';

  /** `onSend`는 보내지 못했으면 false를 돌려준다. */
  constructor(onSend: (text: string) => boolean) {
    this.element = h('section', { className: 'chat', attrs: { 'aria-label': '채팅' } }, this.log, this.input);
    this.input.addEventListener('keydown', (event) => {
      // 한글 조합을 끝내는 Enter는 보내기가 아니다. Safari는 이때 isComposing 없이 229만 준다.
      if (event.isComposing || event.keyCode === 229) return;
      if (event.key === 'Escape') this.input.blur();
      if (event.key !== 'Enter') return;
      event.preventDefault();
      const text = this.input.value.trim();
      if (text !== '') {
        // 못 보낸 말은 다시 쓰지 않아도 되게 그대로 둔다.
        if (!onSend(text)) return;
        this.lastSent = text;
      }
      this.input.value = '';
      // 보내고 나면 바로 다시 걸을 수 있게 한다.
      this.input.blur();
    });
  }

  focus(): void {
    this.input.focus();
  }

  /** 서버가 받지 않은 말을 입력칸에 되돌린다. 그사이 새로 쓰던 말이 있으면 건드리지 않는다. */
  restore(): void {
    if (this.input.value === '') this.input.value = this.lastSent;
  }

  add(tone: ChatTone, text: string, name?: string): void {
    const { log } = this;
    const atBottom = log.scrollHeight - log.scrollTop - log.clientHeight < 4;
    const line = h('li', { className: `chat-${tone}` });
    if (name !== undefined) line.append(h('b', {}, name), ' ');
    line.append(text);
    log.append(line);
    if (log.childElementCount > MAX_LINES) log.firstElementChild!.remove();
    if (atBottom) log.scrollTop = log.scrollHeight;
  }
}
