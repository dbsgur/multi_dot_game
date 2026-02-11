import { h } from './dom';
import { keepFocusOnClick } from './menu-window';

export interface NameActions {
  isBlocked(name: string): boolean;
  block(name: string, on: boolean): void;
  report(name: string): void;
}

/** 대화창의 이름을 누르면 그 옆에 뜨는 작은 메뉴. */
export class NameMenu {
  readonly element = h('div', { className: 'name-menu panel', hidden: true, attrs: { role: 'menu' } });
  private anchor: HTMLElement | null = null;
  private readonly outside = (event: Event) => {
    if (!this.element.contains(event.target as Node)) this.close(false);
  };

  constructor(private readonly actions: NameActions) {
    keepFocusOnClick(this.element);
    this.element.addEventListener('keydown', (event) => this.keyDown(event));
  }

  get isOpen(): boolean {
    return !this.element.hidden;
  }

  /** `byKeyboard`면 첫 항목으로 초점을 옮긴다. */
  open(name: string, anchor: HTMLElement, byKeyboard: boolean): void {
    this.close(false);
    const { actions, element } = this;
    const blocked = actions.isBlocked(name);
    this.anchor = anchor;
    element.setAttribute('aria-label', name);
    element.replaceChildren(
      h('p', { attrs: { 'aria-hidden': 'true' } }, name),
      this.item(blocked ? '차단 풀기' : '차단하기', () => actions.block(name, !blocked)),
      this.item('신고하기', () => actions.report(name)),
    );
    element.hidden = false;
    this.place(anchor.getBoundingClientRect());
    document.addEventListener('pointerdown', this.outside, true);
    if (byKeyboard) element.querySelector('button')!.focus();
  }

  close(restoreFocus = true): void {
    if (!this.isOpen) return;
    const inside = this.element.contains(document.activeElement);
    this.element.hidden = true;
    document.removeEventListener('pointerdown', this.outside, true);
    if (inside && restoreFocus) this.anchor?.focus();
    this.anchor = null;
  }

  private item(text: string, run: () => void): HTMLButtonElement {
    const button = h('button', { type: 'button', attrs: { role: 'menuitem' } }, text);
    button.onclick = () => {
      this.close();
      run();
    };
    return button;
  }

  private keyDown(event: KeyboardEvent): void {
    const { code } = event;
    if (code === 'Enter' || code === 'NumpadEnter' || code === 'Space') return;
    if (code === 'Escape' || code === 'Tab') this.close();
    else if (code === 'ArrowDown' || code === 'ArrowUp') {
      const items = [...this.element.querySelectorAll('button')];
      const at = items.indexOf(document.activeElement as HTMLButtonElement);
      const step = code === 'ArrowDown' ? 1 : -1;
      items[(at + step + items.length) % items.length]!.focus();
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }

  /** 대화창은 아래에 있으므로 이름 위쪽에 띄운다. */
  private place(anchor: DOMRect): void {
    const { offsetWidth: width, offsetHeight: height } = this.element;
    const x = Math.min(anchor.left, innerWidth - width - 8);
    const y = Math.max(8, anchor.top - height - 6);
    this.element.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
  }
}
