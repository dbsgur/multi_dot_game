import { Guide } from '../game/guide';
import type { World } from '../game/world';
import { h } from './dom';
import { withKeys } from './keys';

/** 그때그때 할 일을 한 줄로 알려 준다. 하고 나면 사라진다. */
export class GuidePanel {
  readonly element: HTMLElement;
  private readonly guide = new Guide();
  private readonly title = h('strong');
  private readonly text = h('p');
  private shown = '';

  constructor() {
    const close = h('button', { className: 'guide-close', type: 'button', title: '안내 닫기' }, '×');
    close.setAttribute('aria-label', '안내 닫기');
    close.onclick = () => {
      this.guide.dismiss();
      this.show();
    };
    // 단추를 누른 뒤에 Space가 공격이 아니라 단추를 또 누르지 않게 한다.
    close.onmousedown = (event) => event.preventDefault();
    this.element = h(
      'section',
      { className: 'guide panel', hidden: true, attrs: { 'aria-label': '도움말', 'aria-live': 'polite' } },
      this.title,
      close,
      this.text,
    );
  }

  update(world: World): void {
    this.guide.update(world);
    this.show();
  }

  private show(): void {
    const { hint } = this.guide;
    this.element.hidden = hint === null;
    if (!hint || hint.text === this.shown) return;
    this.shown = hint.text;
    this.title.textContent = hint.title;
    this.text.replaceChildren(...withKeys(hint.text));
  }
}
