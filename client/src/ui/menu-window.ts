import { h } from './dom';

export type Tone = 'plain' | 'good' | 'bad';

/**
 * 게임 위에 뜨는 창 하나. 열려 있어도 걷고 싸울 수 있게 화면을 막지 않는다.
 * 창 자체가 초점을 받으므로 여는 순간에도 게임 키가 그대로 먹고, Tab을 누르면 창 안의 첫 단추로 간다.
 */
export abstract class GameWindow {
  readonly element: HTMLElement;
  protected readonly body = h('div', { className: 'window-body' });
  private readonly message = h('p', { className: 'window-message', attrs: { role: 'status' } });
  private opener: HTMLElement | null = null;

  constructor(
    className: string,
    title: string,
    private readonly onClose: () => void,
  ) {
    const close = h(
      'button',
      { className: 'window-close', type: 'button', attrs: { 'aria-label': `${title} 닫기` } },
      '×',
    );
    close.onclick = () => this.close();
    this.element = h(
      'section',
      {
        className: `window panel ${className}`,
        hidden: true,
        tabIndex: -1,
        attrs: { role: 'dialog', 'aria-label': title },
      },
      h('header', { className: 'window-head' }, h('h2', {}, title), close),
      this.body,
      this.message,
    );
    this.element.addEventListener('keydown', (event) => this.keyDown(event));
    keepFocusOnClick(this.element);
  }

  get isOpen(): boolean {
    return !this.element.hidden;
  }

  open(): void {
    const { activeElement } = document;
    this.opener = activeElement instanceof HTMLElement ? activeElement : null;
    this.element.hidden = false;
    this.say('');
    this.refresh(true);
    this.element.focus({ preventScroll: true });
  }

  close(): void {
    if (!this.isOpen) return;
    const inside = this.element.contains(document.activeElement);
    this.element.hidden = true;
    if (inside) {
      // 창을 연 단추로 돌아간다. 없으면 게임 화면이다.
      if (this.opener?.isConnected) this.opener.focus({ preventScroll: true });
      else (document.activeElement as HTMLElement | null)?.blur();
    }
    this.onClose();
  }

  /** 방금 한 일의 결과를 창 아래에 알린다. */
  say(text: string, tone: Tone = 'plain'): void {
    this.message.textContent = text;
    this.message.dataset['tone'] = tone;
  }

  /** 가진 것이 바뀌었을 수 있다. `force`가 아니면 달라졌을 때만 다시 그린다. */
  abstract refresh(force?: boolean): void;

  /**
   * 내용을 갈아 끼우되, 자판으로 고르던 자리는 잃지 않는다. 자리는 `data-key`로 찾는다.
   * 그 자리가 없어졌거나 잠겼으면 `data-next`가 붙은 곳으로, 그것도 없으면 창으로 간다.
   */
  protected render(...children: Node[]): void {
    const { body } = this;
    const active = document.activeElement as HTMLElement | null;
    const key = body.contains(active) ? active?.dataset['key'] : undefined;
    const { scrollTop } = body;
    body.replaceChildren(...children);
    body.scrollTop = scrollTop;
    if (key === undefined) return;
    const same = body.querySelector<HTMLElement>(`[data-key="${CSS.escape(key)}"]:enabled`);
    const next = same ? null : body.querySelector<HTMLElement>('[data-next]:enabled');
    if (next) next.focus();
    else (same ?? this.element).focus({ preventScroll: true });
  }

  private keyDown(event: KeyboardEvent): void {
    if (event.isComposing) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      this.close();
    } else if (event.code === 'Tab') {
      // 창 안에서는 다음 대상이 아니라 다음 단추로 간다.
      event.stopPropagation();
    }
  }
}

/** 마우스로 누른 단추에 초점이 남으면 그다음 Space가 공격이 아니라 그 단추를 또 누른다. */
export function keepFocusOnClick(element: HTMLElement): void {
  element.addEventListener('mousedown', (event) => {
    if ((event.target as Element).closest('button')) event.preventDefault();
  });
}
