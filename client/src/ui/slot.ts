import type { Cooldown } from '../game/world';
import { type Sheet, uiIcon } from '../render/sheet';
import { h, setText } from './dom';
import { drawIcon } from './icon';

const ICON_ZOOM = 2;
/** 조건을 두 줄로 나눌 자리. "20레벨"은 숫자 뒤, "전념 2번"은 띄어 쓴 곳. */
const LAST_WORD = / (?=\S+$)|(?<=\d)(?=레벨$)/;

/** 아래쪽 칸 하나의 지금 모습. */
export interface SlotView {
  /** 시트에 있는 그림 이름. */
  icon: string;
  /** 화면 낭독기가 읽을 이름과 상태. */
  label: string;
  /** 오른쪽 아래의 숫자. 마력이나 가진 수. */
  corner?: string;
  /** 잠겨 있으면 여는 조건. */
  lock?: string | null;
  /** 지금 쓸 수 없으면 까닭에 따른 모습. */
  state?: 'locked' | 'poor' | 'far' | 'miss' | null;
  /** 전념으로 다음에 열릴 칸. */
  next?: boolean;
  /** 열린 필살기. */
  ultimate?: boolean;
  cooldown?: Cooldown | null;
  /** 모든 공격이 함께 쉬는 짧은 시간. 숫자 없이 덮개만 내린다. */
  rest?: Cooldown | null;
}

/** 자판의 키 하나와 짝을 이루는 칸. 누르면 그 키와 똑같이 동작한다. */
export class Slot {
  readonly element: HTMLButtonElement;
  private readonly icon = h('span', { className: 'slot-icon' });
  private readonly cover = h('span', { className: 'slot-cover' });
  private readonly seconds = h('span', { className: 'slot-seconds' });
  private readonly lock = h('span', { className: 'slot-lock' });
  private readonly corner = h('span', { className: 'slot-corner' });
  private readonly key = h('span', { className: 'slot-key', attrs: { 'aria-hidden': 'true' } });
  private shownIcon = '';
  private sweep: { cooldown: Cooldown; animation: Animation } | null = null;

  /** `shortcut`은 `aria-keyshortcuts`의 값, `key`는 칸에 적는 글자. */
  constructor(
    private readonly sheet: Sheet,
    key: string,
    shortcut: string,
  ) {
    this.element = h(
      'button',
      { className: 'slot', type: 'button', attrs: { 'aria-keyshortcuts': shortcut } },
      this.icon,
      this.cover,
      this.seconds,
      h('span', { className: 'slot-padlock' }, drawIcon(sheet, uiIcon('lock'), 1, 'pixel-icon')),
      this.lock,
      this.key,
      this.corner,
    );
    this.key.textContent = key;
  }

  /** 누르는 키가 바뀌는 칸에서 쓴다. */
  setKey(key: string): void {
    if (this.key.textContent === key) return;
    this.key.textContent = key;
    this.element.setAttribute('aria-keyshortcuts', key);
  }

  show(view: SlotView, now: number): void {
    const { element } = this;
    const { icon, label, corner = '', lock = null, state = null, next = false, ultimate = false } = view;
    if (icon !== this.shownIcon) {
      this.shownIcon = icon;
      this.icon.replaceChildren(drawIcon(this.sheet, icon, ICON_ZOOM, 'pixel-icon'));
    }
    for (const name of ['locked', 'poor', 'far', 'miss'] as const) element.classList.toggle(name, state === name);
    element.classList.toggle('next', next);
    element.classList.toggle('ultimate', ultimate);
    setText(this.corner, state === 'locked' ? '' : corner);
    setText(this.lock, lock?.replace(LAST_WORD, '\n') ?? '');

    const left = leftOf(view.cooldown, now);
    const rest = leftOf(view.rest, now);
    const waiting = left >= rest ? view.cooldown : view.rest;
    setText(this.seconds, left > 0 ? String(Math.ceil(left / 1000)) : '');
    this.animate(Math.max(left, rest) > 0 ? waiting! : null, Math.max(left, rest));
    const spoken = `${label}${left > 0 ? ', 재사용 대기 중' : ''}`;
    if (element.getAttribute('aria-label') === spoken) return;
    element.setAttribute('aria-label', spoken);
    element.setAttribute('aria-disabled', String(state === 'locked' || left > 0));
  }

  /** 남은 시간만큼 덮개가 내려간다. 매 프레임 고치지 않고 브라우저에 맡긴다. */
  private animate(cooldown: Cooldown | null, left: number): void {
    if (this.sweep?.cooldown === cooldown || (!this.sweep && !cooldown)) return;
    this.sweep?.animation.cancel();
    this.sweep = cooldown && {
      cooldown,
      animation: this.cover.animate(
        [{ transform: `scaleY(${Math.min(1, left / cooldown.ms)})` }, { transform: 'scaleY(0)' }],
        { duration: left },
      ),
    };
  }
}

function leftOf(cooldown: Cooldown | null | undefined, now: number): number {
  return cooldown ? cooldown.start + cooldown.ms - now : 0;
}
