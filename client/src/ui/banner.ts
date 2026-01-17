import { h } from './dom';

const SHOW_MS = 3200;

export type BannerTone = 'zone' | 'danger' | 'levelup';

/** 위쪽에 잠깐 떴다 사라지는 큰 글씨. 새 구역에 들어가거나 레벨이 올랐을 때 쓴다. */
export class Banner {
  readonly element = h('div', { className: 'banner', attrs: { 'aria-live': 'polite' } });
  private timer: ReturnType<typeof setTimeout> | undefined;

  show(tone: BannerTone, title: string, ...details: string[]): void {
    this.element.replaceChildren(
      h(
        'div',
        { className: `banner-${tone}` },
        h('strong', {}, title),
        ...details.map((detail) => h('p', {}, detail)),
      ),
    );
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.element.replaceChildren(), SHOW_MS);
  }
}
