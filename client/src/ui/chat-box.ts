import { MAX_CHAT_CHARS } from '../net/protocol';
import { h } from './dom';
import { keepFocusOnClick } from './menu-window';

const MAX_LINES = 100;

export type ChatTone = 'say' | 'mine' | 'system' | 'notice';

export interface ChatActions {
  /** 보내지 못했으면 false. */
  send(text: string): boolean;
  /** 남의 이름을 눌렀다. */
  openName(name: string, anchor: HTMLElement, byKeyboard: boolean): void;
}

export class ChatBox {
  readonly element: HTMLElement;
  private readonly log = h('ol', {
    className: 'chat-log',
    tabIndex: 0,
    attrs: { role: 'log', 'aria-label': '대화. 위아래 화살표로 이름을 고릅니다' },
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

  /** 위로 올려 읽는 동안 온 말이 있다는 표시. 누르면 맨 아래로 간다. */
  private readonly unread = h(
    'button',
    { className: 'chat-unread', type: 'button', hidden: true, onclick: () => this.toBottom() },
    '새 말',
  );

  private lastSent = '';

  constructor(private readonly actions: ChatActions) {
    this.element = h(
      'section',
      { className: 'chat', attrs: { 'aria-label': '채팅' } },
      this.log,
      this.unread,
      this.input,
    );
    keepFocusOnClick(this.element);
    this.log.addEventListener('keydown', (event) => this.pickName(event));
    this.log.addEventListener('scroll', () => this.checkRead(), { passive: true });
    this.input.addEventListener('keydown', (event) => {
      // 한글 조합을 끝내는 Enter는 보내기가 아니다. Safari는 이때 isComposing 없이 229만 준다.
      if (event.isComposing || event.keyCode === 229) return;
      if (event.key === 'Escape') this.input.blur();
      if (event.key !== 'Enter') return;
      event.preventDefault();
      const text = this.input.value.trim();
      if (text !== '') {
        const sent = actions.send(text);
        // 내 말과 그 답, 보내지 못한 까닭이 모두 맨 아래에 온다.
        this.toBottom();
        // 못 보낸 말은 다시 쓰지 않아도 되게 그대로 둔다.
        if (!sent) return;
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
    const { log, atBottom } = this;
    const line = h('li', { className: `chat-${tone}` });
    if (name !== undefined) line.append(tone === 'say' ? this.nameButton(name) : h('b', {}, name), ' ');
    line.append(text);
    log.append(line);
    if (log.childElementCount > MAX_LINES) log.firstElementChild!.remove();
    if (atBottom) this.toBottom();
    else this.unread.hidden = false;
  }

  /** 차단한 사람이 이미 한 말도 지운다. */
  drop(names: readonly string[]): void {
    for (const button of this.nameButtons()) {
      if (names.includes(button.textContent!)) button.closest('li')!.remove();
    }
    this.checkRead();
  }

  private get atBottom(): boolean {
    const { scrollHeight, scrollTop, clientHeight } = this.log;
    return scrollHeight - scrollTop - clientHeight < 4;
  }

  private toBottom(): void {
    this.log.scrollTop = this.log.scrollHeight;
    this.unread.hidden = true;
  }

  private checkRead(): void {
    if (this.atBottom) this.unread.hidden = true;
  }

  private nameButton(name: string): HTMLButtonElement {
    const button = h(
      'button',
      {
        className: 'chat-name',
        type: 'button',
        // 말이 쌓일수록 Tab을 여러 번 눌러야 하지 않게 화살표로만 간다.
        tabIndex: -1,
        title: '차단, 신고',
        attrs: { 'aria-haspopup': 'menu' },
      },
      name,
    );
    button.onclick = ({ detail }) => this.actions.openName(name, button, detail === 0);
    return button;
  }

  private nameButtons(): HTMLButtonElement[] {
    return [...this.log.querySelectorAll<HTMLButtonElement>('.chat-name')];
  }

  private pickName(event: KeyboardEvent): void {
    const { code } = event;
    if (code !== 'ArrowUp' && code !== 'ArrowDown') return;
    event.preventDefault();
    event.stopPropagation();
    const names = this.nameButtons();
    const at = names.indexOf(document.activeElement as HTMLButtonElement);
    // 처음에는 가장 최근에 말한 사람부터 고른다.
    const next = at < 0 ? names.length - 1 : at + (code === 'ArrowUp' ? -1 : 1);
    names[Math.max(0, Math.min(names.length - 1, next))]?.focus();
  }
}
