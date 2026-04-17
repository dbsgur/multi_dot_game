import { BAG, POTION_KEYS } from '../game/data';
import { bagOf, itemOf } from '../game/gear';
import { openSlots } from '../game/rebirth';
import type { ItemStack } from '../game/world';
import { Slot } from '../net/protocol';
import { itemIcon } from '../render/sheet';
import { actionButtons, actionsFor } from './bag-actions';
import { gearCard, gearSlot } from './bag-card';
import { h } from './dom';
import { drawIcon } from './icon';
import type { MenuContext } from './menu-context';
import { walkByArrows } from './menu-grid';
import { GameWindow } from './menu-window';
import { tryOn } from './try-on';

const SLOT_NAMES: Readonly<Record<number, string>> = {
  [Slot.Main]: '손',
  [Slot.Spare]: '예비',
  [Slot.Armor]: '갑옷',
  [Slot.Accessory]: '장신구',
};

/** 낀 것과 가방에 든 것을 보고 바꿔 끼운다. */
export class BagWindow extends GameWindow {
  private picked: number | null = null;
  private drawn = '';

  /** `fresh`는 얻은 뒤 아직 가방에서 보지 않은 것. */
  constructor(
    private readonly context: MenuContext,
    private readonly fresh: Set<number>,
    onClose: () => void,
  ) {
    super('bag', '가방', onClose);
    context.tooltip.attach(this.body, ({ dataset }) => {
      const stack = this.find(Number(dataset['uid']));
      return stack && stack.uid !== this.picked ? gearCard(context.sheet, context.world, stack) : null;
    });
  }

  override open(): void {
    this.picked = null;
    super.open();
  }

  refresh(force = false): void {
    const { world, sheet } = this.context;
    const { inventory, stats, focus, boons } = world;
    if (!stats) return;
    const { level, atk, def, gold, hp_potion, mp_potion } = stats;
    const state = JSON.stringify([
      inventory, level, atk, def, gold, hp_potion, mp_potion, focus.counts, boons,
    ]);
    if (!force && state === this.drawn) return;
    this.drawn = state;

    const bag = bagOf(inventory);
    const slot = (stack: ItemStack) => {
      const button = gearSlot(sheet, world, stack, {
        selected: stack.uid === this.picked,
        fresh: this.fresh.has(stack.uid),
      });
      button.onclick = () => this.pick(stack.uid);
      return button;
    };
    const place = (at: number) => {
      const name = SLOT_NAMES[at] ?? '추가';
      const stack = world.worn(at);
      return h(
        'div',
        {},
        stack && itemOf(stack)
          ? slot(stack)
          : h('div', { className: 'gear empty', attrs: { 'aria-label': `${name} 칸 비었음` } }),
        h('span', { className: 'dim', attrs: { 'aria-hidden': 'true' } }, name),
      );
    };
    const numbers = h(
      'dl',
      { className: 'stats' },
      h('dt', {}, '공격력'), h('dd', {}, String(atk)),
      h('dt', {}, '방어력'), h('dd', {}, String(def)),
    );
    const arms = openSlots(boons).map(place);
    const clothes = [Slot.Armor, Slot.Accessory].map(place);
    // 무기 칸이 늘면 한 줄에 다 들어가지 않는다.
    const rows =
      boons.slots > 0
        ? [h('div', { className: 'worn arms' }, ...arms), h('div', { className: 'worn' }, ...clothes, numbers)]
        : [h('div', { className: 'worn' }, ...arms, ...clothes, numbers)];
    const worn = h(
      'div',
      { className: 'worn-rows', attrs: { role: 'group', 'aria-label': '낀 장비' } },
      ...rows,
    );
    const grid = h(
      'div',
      { className: 'gear-grid', attrs: { role: 'group', 'aria-label': '가방 속 장비' } },
      ...bag.map(slot),
      ...Array.from({ length: Math.max(0, BAG.size - bag.length) }, () =>
        h('div', { className: 'gear empty', attrs: { 'aria-hidden': 'true' } }),
      ),
    );
    this.render(
      worn,
      h(
        'p',
        { className: 'window-line' },
        '가방',
        h('span', { className: bag.length >= BAG.warnAt ? 'bad' : 'dim' }, `${bag.length} / ${BAG.size}칸`),
      ),
      grid,
      this.detail(),
      h(
        'ul',
        { className: 'purse', attrs: { 'aria-label': '물약과 골드' } },
        this.holding('hp_potion', '체력 물약', `${hp_potion}`, POTION_KEYS[0]),
        this.holding('mp_potion', '마력 물약', `${mp_potion}`, POTION_KEYS[1]),
        this.holding('gold', '골드', gold.toLocaleString('ko-KR')),
      ),
    );
    walkByArrows(worn, '.gear:not(.empty)');
    walkByArrows(grid, '.gear:not(.empty)');
  }

  override close(): void {
    this.fresh.clear();
    super.close();
  }

  private pick(uid: number): void {
    this.picked = this.picked === uid ? null : uid;
    this.fresh.delete(uid);
    this.context.tooltip.hide();
    this.say('');
    this.refresh(true);
  }

  private detail(): HTMLElement {
    const { sheet, world } = this.context;
    const stack = this.picked === null ? null : this.find(this.picked);
    if (!stack) {
      return h('div', { className: 'detail dim' }, '장비를 누르면 끼우거나 벗을 수 있습니다.');
    }
    const actions = actionsFor(stack, world);
    return h(
      'div',
      { className: 'detail', attrs: { role: 'group', 'aria-label': '고른 장비' } },
      // 가방에 든 것이면 꼈을 때의 모습도 보여 준다.
      gearCard(sheet, world, stack, ...(stack.slot === Slot.Bag ? tryOn(world, stack.item) : [])),
      ...(stack.slot === Slot.Main && actions.length === 0
        ? [h('p', { className: 'dim' }, '손에 든 무기는 벗을 수 없습니다. 다른 무기를 들면 바뀝니다.')]
        : [actionButtons(actions, this.context, (...message) => this.say(...message))]),
    );
  }

  private holding(icon: string, name: string, count: string, key?: string): HTMLElement {
    return h(
      'li',
      { title: name },
      drawIcon(this.context.sheet, itemIcon(icon), 1, 'gear-icon'),
      h('span', { className: 'sr-only' }, name),
      count,
      ...(key ? [h('kbd', { attrs: { 'aria-label': `${key} 키로 씀` } }, key)] : []),
    );
  }

  private find(uid: number): ItemStack | null {
    return this.context.world.inventory.find((stack) => stack.uid === uid && itemOf(stack)) ?? null;
  }
}
