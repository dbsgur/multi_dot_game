import type { Death } from '../game/world';
import { h, setText } from './dom';

/** 서버는 쓰러진 지 3초 뒤에 마을에서 깨운다. */
const REVIVE_MS = 3000;

export class DeathPanel {
  readonly element: HTMLElement;
  private readonly countdown = h('p');
  private readonly loss = h('p', { className: 'death-loss' });

  constructor() {
    this.element = h(
      'section',
      { className: 'death', hidden: true, attrs: { 'aria-label': '쓰러짐', 'aria-live': 'polite' } },
      h('div', { className: 'panel' }, h('strong', {}, '쓰러졌습니다'), this.countdown, this.loss),
    );
  }

  update(death: Death | null, now: number): void {
    this.element.hidden = death === null;
    if (!death) return;
    const seconds = Math.ceil((death.at + REVIVE_MS - now) / 1000);
    setText(
      this.countdown,
      seconds > 0 ? `${seconds}초 뒤 마을에서 깨어납니다.` : '마을로 돌아가고 있습니다.',
    );
    setText(this.loss, death.lostExp ? `잃은 경험치 ${death.lostExp}` : '');
  }
}
