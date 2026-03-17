import { ITEMS, kindOf } from '../game/data';
import { wouldBreak } from '../game/focus';
import { rackOf } from '../game/gear';
import { openSlots } from '../game/rebirth';
import type { ItemStack, World } from '../game/world';
import { Slot } from '../net/protocol';
import { type Sheet, itemIcon } from '../render/sheet';
import { h } from './dom';
import { drawIcon } from './icon';
import { keepFocusOnClick } from './menu-window';

/** 환생해서 늘린 무기 칸들. 바꿔 들어도 자리가 그대로라 눈과 손이 외울 수 있다. */
export class WeaponRack {
  readonly element = h('div', {
    className: 'weapon-rack',
    hidden: true,
    attrs: { role: 'group', 'aria-label': '무기걸이' },
  });
  private drawn = '';

  /** `take`는 `place`번째(0부터) 자리를 눌렀을 때. */
  constructor(
    private readonly sheet: Sheet,
    private readonly take: (place: number) => void,
  ) {
    keepFocusOnClick(this.element);
  }

  update({ inventory, boons, focus, stats }: World): void {
    this.element.hidden = boons.slots === 0;
    if (boons.slots === 0 || !stats) return;
    const arms = rackOf(inventory);
    const cells = openSlots(boons).map((_, place) => {
      const arm = arms[place] ?? null;
      return { arm, risky: arm !== null && wouldBreak(focus, stats.level, kindOf(arm.item)) };
    });
    const state = JSON.stringify(cells);
    if (state === this.drawn) return;
    this.drawn = state;
    // 자판으로 누르던 칸의 초점을 새 칸으로 옮긴다.
    const focused = [...this.element.children].indexOf(document.activeElement!);
    this.element.replaceChildren(...cells.map(({ arm, risky }, place) => this.cell(arm, risky, place)));
    (this.element.children[focused] as HTMLElement | undefined)?.focus({ preventScroll: true });
  }

  private cell(arm: ItemStack | null, risky: boolean, place: number): HTMLElement {
    const item = arm && ITEMS.get(arm.item)!;
    const held = arm?.slot === Slot.Main;
    const name = item ? `${item.name}${held ? ', 들고 있음' : ''}` : '빈 칸';
    const label = `${name}${risky ? ', 싸우면 전념이 끝남' : ''}`;
    const button = h(
      'button',
      {
        className: `rack-cell${item ? '' : ' empty'}${held ? ' held' : ''}`,
        type: 'button',
        title: `${label} (Shift+${place + 1})`,
        attrs: { 'aria-label': label, 'aria-keyshortcuts': `Shift+${place + 1}` },
      },
      ...(item ? [drawIcon(this.sheet, itemIcon(item.key), 1, 'pixel-icon')] : []),
      ...(risky ? [h('span', { className: 'rack-risk' })] : []),
    );
    button.onclick = () => this.take(place);
    return button;
  }
}
