import { type LastingEffect, describeStatus, statusText } from '../game/status';
import { type Sheet, statusIcon } from '../render/sheet';
import { h, setText } from './dom';
import { drawIcon } from './icon';

const ICON_ZOOM = 2;
/** 이보다 오래 남았으면 분으로 적는다. */
const MINUTE_S = 60;

interface Chip {
  element: HTMLElement;
  seconds: HTMLElement;
}

/** 걸려 있는 효과를 그림과 남은 시간으로 늘어놓는다. `named`면 건 사람의 이름도 적는다. */
export class StatusRow {
  readonly element = h('ul', { className: 'statuses', attrs: { 'aria-label': '걸린 효과' } });
  private readonly chips = new Map<string, Chip>();

  constructor(
    private readonly sheet: Sheet,
    private readonly named = false,
  ) {}

  update(effects: readonly LastingEffect[], now: number): void {
    const kept = new Set<string>();
    for (const effect of effects) {
      const text = statusText(effect);
      if (!text) continue;
      kept.add(text);
      const { seconds } = this.chips.get(text) ?? this.add(text, effect);
      setText(seconds, leftText(effect.until - now));
    }
    for (const [text, { element }] of this.chips) {
      if (kept.has(text)) continue;
      element.remove();
      this.chips.delete(text);
    }
    this.element.hidden = this.chips.size === 0;
  }

  private add(text: string, { kind, by }: LastingEffect): Chip {
    const seconds = h('span');
    const { good } = describeStatus(kind)!;
    const element = h(
      'li',
      { className: `status ${good ? 'good' : 'bad'}`, title: text },
      drawIcon(this.sheet, statusIcon(kind)!, ICON_ZOOM, 'pixel-icon'),
      h('span', { className: 'sr-only' }, text),
      seconds,
      ...(this.named && by !== null
        ? [h('span', { className: 'status-by', attrs: { 'aria-hidden': 'true' } }, by)]
        : []),
    );
    this.element.append(element);
    const chip = { element, seconds };
    this.chips.set(text, chip);
    return chip;
  }
}

function leftText(ms: number): string {
  const seconds = Math.ceil(ms / 1000);
  return seconds > MINUTE_S ? `${Math.ceil(seconds / MINUTE_S)}분` : `${seconds}`;
}
