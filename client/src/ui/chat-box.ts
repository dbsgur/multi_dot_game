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

  constructor(onSend: (text: string) => void) {
    this.element = h('section', { className: 'chat', attrs: { 'aria-label': '채팅' } }, this.log, this.input);
    this.input.addEventListener('keydown', (event) => {
      // 한글 조합을 끝내는 Enter는 보내기가 아니다. Safari는 이때 isComposing 없이 229만 준다.
      if (event.isComposing || event.keyCode === 229) return;
      if (event.key === 'Escape') this.input.blur();
      if (event.key !== 'Enter') return;
      event.preventDefault();
      const text = this.input.value.trim();
      if (text !== '') onSend(text);
      this.input.value = '';
      // 보내고 나면 바로 다시 걸을 수 있게 한다.
      this.input.blur();
    });
  }

  focus(): void {
    this.input.focus();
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
