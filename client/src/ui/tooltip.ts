import { h } from './dom';

const GAP = 8;

/**
 * 장비 위에 마우스를 올리거나 자판으로 고르면 뜨는 설명.
 * 같은 내용이 단추의 이름에 들어 있어 화면 낭독기에는 숨긴다.
 */
export class Tooltip {
  readonly element = h('div', {
    className: 'tooltip panel',
    hidden: true,
    attrs: { 'aria-hidden': 'true' },
  });
  private anchor: Element | null = null;

  /** `describe`는 설명할 것이 아니면 null을 돌려준다. */
  attach(container: HTMLElement, describe: (target: HTMLElement) => HTMLElement | null): void {
    const show = (target: EventTarget | null) => {
      const anchor = (target as Element | null)?.closest<HTMLElement>('[data-uid], [data-entry]');
      if (!anchor || !container.contains(anchor)) return this.hide();
      if (anchor === this.anchor) return;
      const content = describe(anchor);
      if (!content) return this.hide();
      this.anchor = anchor;
      this.element.replaceChildren(content);
      this.element.hidden = false;
      this.place(anchor);
    };
    // 손가락으로 누르면 설명 칸이 따로 바뀌므로 띄우지 않는다.
    container.addEventListener('pointerover', (event) => {
      if (event.pointerType === 'mouse') show(event.target);
    });
    container.addEventListener('pointerleave', () => this.hide());
    container.addEventListener('focusin', ({ target }) => {
      if ((target as Element).matches(':focus-visible')) show(target);
    });
    container.addEventListener('focusout', () => this.hide());
    container.addEventListener('scroll', () => this.hide(), { capture: true, passive: true });
  }

  /** 가리키던 칸이 다시 그려져 사라졌으면 함께 사라진다. */
  sync(): void {
    if (this.anchor && !this.anchor.isConnected) this.hide();
  }

  hide(): void {
    this.anchor = null;
    this.element.hidden = true;
  }

  /**
   * 고르던 칸과 단추를 덮지 않게, 칸이 든 창의 왼쪽 바깥에 둔다.
   * 좁아서 자리가 없으면 칸의 왼쪽이나 오른쪽에 둔다. 화면 밖으로 나가지 않게 밀어 넣는다.
   */
  private place(anchor: HTMLElement): void {
    const { offsetWidth: width, offsetHeight: height } = this.element;
    const cell = anchor.getBoundingClientRect();
    const frame = anchor.closest('.window')?.getBoundingClientRect() ?? cell;
    const left = [frame.left, cell.left].map((edge) => edge - GAP - width).find((x) => x >= GAP);
    const x = left ?? Math.min(cell.right + GAP, innerWidth - width - GAP);
    const y = Math.max(GAP, Math.min(cell.top, innerHeight - height - GAP));
    this.element.style.transform = `translate(${Math.round(Math.max(GAP, x))}px, ${Math.round(y)}px)`;
  }
}
