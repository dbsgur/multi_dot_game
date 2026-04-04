import type { Death } from '../game/world';
import { h, setText } from './dom';

/** 서버는 쓰러진 지 3초 뒤에 안전지대에서 깨운다. */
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

  /** `home`은 깨어날 곳의 이름. */
  update(death: Death | null, home: string, now: number): void {
    this.element.hidden = death === null;
    if (!death) return;
    // 화면을 그리는 때는 소식이 온 때보다 조금 앞설 수 있다.
    const seconds = Math.ceil(Math.min(REVIVE_MS, death.at + REVIVE_MS - now) / 1000);
    setText(this.countdown, `${seconds > 0 ? `${seconds}초 뒤` : '곧'} ${home}에서 깨어납니다.`);
    setText(this.loss, death.lostExp ? `잃은 경험치 ${death.lostExp}` : '');
  }
}
