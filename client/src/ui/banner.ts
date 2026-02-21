import { type BannerTone, BannerQueue, type News, TIMING } from './banner-queue';
import { h } from './dom';

/** 위쪽에 잠깐 떴다 사라지는 큰 글씨. 새 구역에 들어가거나 레벨이 올랐을 때 쓴다. */
export class Banner {
  readonly element = h('div', { className: 'banner', attrs: { 'aria-live': 'polite' } });
  private readonly queue = new BannerQueue();
  private shown: News | null = null;

  /** 앞의 것이 아직 떠 있으면 그 뒤에 이어서 뜬다. */
  show(tone: BannerTone, title: string, ...details: string[]): void {
    this.queue.add({ tone, title, details }, performance.now());
  }

  update(now: number): void {
    const news = this.queue.current(now);
    if (news === this.shown) return;
    this.shown = news;
    this.element.replaceChildren(...(news ? [draw(news)] : []));
  }
}

function draw({ tone, title, details }: News): HTMLElement {
  const box = h(
    'div',
    { className: `banner-${tone}` },
    h('strong', {}, title),
    ...details.map((detail) => h('p', {}, detail)),
  );
  box.style.animationDuration = `${TIMING[tone].showMs}ms`;
  return box;
}
