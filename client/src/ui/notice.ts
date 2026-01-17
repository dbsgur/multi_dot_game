import { h } from './dom';

const SHOW_MS = 2000;
/** 같은 말은 이 안에 다시 하지 않는다. */
const REPEAT_MS = 3000;

/** 단추 위에 잠깐 보이는 한 줄 안내. */
export class Notice {
  readonly element = h('p', { className: 'notice', attrs: { 'aria-live': 'polite' } });
  private last = { text: '', at: -Infinity };
  private timer: ReturnType<typeof setTimeout> | undefined;

  show(text: string, now: number): void {
    if (text === this.last.text && now - this.last.at < REPEAT_MS) return;
    this.last = { text, at: now };
    this.element.textContent = text;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => (this.element.textContent = ''), SHOW_MS);
  }
}
