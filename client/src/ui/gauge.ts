import { h, setText } from './dom';

/** 이름과 값이 적힌 막대. */
export class Gauge {
  readonly element: HTMLElement;
  private readonly fill = h('span', { className: 'gauge-fill' });
  private readonly text = h('span', { className: 'gauge-text' });
  private shown = '';

  constructor(kind: string, label: string) {
    this.element = h(
      'div',
      {
        className: `gauge ${kind}`,
        attrs: { role: 'meter', 'aria-label': label, 'aria-valuemin': '0', 'aria-valuemax': '100' },
      },
      this.fill,
      h('span', { className: 'gauge-label' }, label),
      this.text,
    );
  }

  /** `ratio`는 0~1. */
  set(ratio: number, text: string): void {
    const percent = Math.floor(ratio * 100);
    const shown = `${percent} ${text}`;
    if (shown === this.shown) return;
    this.shown = shown;
    this.fill.style.transform = `scaleX(${ratio})`;
    setText(this.text, text);
    this.element.setAttribute('aria-valuenow', String(percent));
    this.element.setAttribute('aria-valuetext', text);
  }
}
