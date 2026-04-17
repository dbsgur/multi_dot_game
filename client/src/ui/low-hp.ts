import { POTION_KEYS } from '../game/data';
import type { Stats } from '../game/world';
import { h } from './dom';
import { withKeys } from './keys';

/** 체력이 이 비율 아래면 알린다. */
const LOW_HP = 0.3;

/** 체력이 낮은 동안 할 일. 낮지 않으면 null. */
export function lowHpText({ hp, max_hp, hp_potion }: Stats): string | null {
  if (hp <= 0 || hp / max_hp >= LOW_HP) return null;
  const way = hp_potion > 0 ? `\`${POTION_KEYS[0]}\` 물약 ${hp_potion}개` : '안전 구역에서는 빨리 회복됩니다';
  return `체력이 낮습니다. ${way}`;
}

/** 체력이 낮은 동안 내내 떠 있는 줄. 거절 안내가 덮지 않게 자리를 따로 쓴다. */
export class LowHpLine {
  readonly element = h('p', { className: 'low-hp-line', attrs: { 'aria-live': 'polite' } });
  private shown: string | null = null;

  /** 떠 있으면 true. */
  update(stats: Stats | null): boolean {
    const text = stats && lowHpText(stats);
    if (text !== this.shown) {
      this.shown = text;
      this.element.replaceChildren(...(text === null ? [] : withKeys(text)));
    }
    return text !== null;
  }
}
