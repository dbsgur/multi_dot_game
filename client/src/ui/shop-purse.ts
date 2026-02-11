import type { Stats } from '../game/world';
import { type Sheet, itemIcon } from '../render/sheet';
import { h } from './dom';
import { drawIcon } from './icon';

/** 가진 골드. 상점과 대장간의 머리에 늘 보인다. */
export function purseLine(sheet: Sheet, { gold }: Stats): HTMLElement {
  return h(
    'span',
    { className: 'purse-line' },
    drawIcon(sheet, itemIcon('gold'), 1, 'gear-icon'),
    h('span', { className: 'sr-only' }, '가진 골드'),
    gold.toLocaleString('ko-KR'),
  );
}
