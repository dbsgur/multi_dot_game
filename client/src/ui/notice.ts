import { h } from './dom';
import { withKeys } from './keys';

/** 같은 말은 이 안에 다시 하지 않는다. */
const REPEAT_MS = 3000;

/** 스킬 칸 위에 잠깐 보이는 한 줄 안내. 백틱으로 감싼 말은 키 모양으로 적는다. */
export class Notice {
  readonly element: HTMLElement;
  private last = { text: '', at: -Infinity };
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    className = 'notice',
    private readonly showMs = 2000,
  ) {
    this.element = h('p', { className, attrs: { 'aria-live': 'polite' } });
  }

  show(text: string, now: number): void {
    if (text === this.last.text && now - this.last.at < REPEAT_MS) return;
    this.last = { text, at: now };
    this.element.replaceChildren(...withKeys(text));
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.element.replaceChildren(), this.showMs);
  }
}
