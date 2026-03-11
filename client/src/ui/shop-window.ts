import { itemOf } from '../game/gear';
import { gearCard } from './bag-card';
import { h } from './dom';
import type { MenuContext } from './menu-context';
import { GameWindow } from './menu-window';
import { purseLine } from './shop-purse';
import { ShopBuy } from './shop-buy';
import { ShopSell } from './shop-sell';

/** 마을 상점. 사기와 팔기. */
export class ShopWindow extends GameWindow {
  private tab: 'buy' | 'sell' = 'buy';
  private readonly buy: ShopBuy;
  private readonly sell: ShopSell;
  private drawn = '';

  constructor(
    private readonly context: MenuContext,
    onClose: () => void,
  ) {
    super('shop', '상점', onClose);
    const host = {
      redraw: () => this.refresh(true),
      say: (...message: Parameters<GameWindow['say']>) => this.say(...message),
    };
    this.buy = new ShopBuy(context, host);
    this.sell = new ShopSell(context, host);
    context.tooltip.attach(this.body, ({ dataset }) => {
      const stack = context.world.inventory.find(({ uid }) => uid === Number(dataset['uid']));
      return stack && itemOf(stack) ? gearCard(context.sheet, context.world, stack) : null;
    });
  }

  override open(): void {
    this.tab = 'buy';
    this.buy.reset();
    this.sell.reset();
    super.open();
  }

  rejected(): void {
    this.buy.rejected();
    this.sell.rejected();
    this.refresh(true);
  }

  refresh(force = false): void {
    const { inventory, stats, focus, boons } = this.context.world;
    if (!stats) return;
    const { level, gold, hp_potion, mp_potion } = stats;
    const state = JSON.stringify([inventory, level, gold, hp_potion, mp_potion, focus.counts, boons]);
    if (!force && state === this.drawn) return;
    this.drawn = state;
    this.buy.settle();
    this.sell.settle();
    this.context.tooltip.hide();
    this.render(
      h(
        'div',
        { className: 'tabs' },
        this.tabButton('buy', '사기'),
        this.tabButton('sell', '팔기'),
        purseLine(this.context.sheet, stats),
      ),
      ...(this.tab === 'buy' ? this.buy.draw(stats) : this.sell.draw()),
    );
  }

  private tabButton(tab: 'buy' | 'sell', text: string): HTMLElement {
    const button = h(
      'button',
      {
        className: 'tab',
        type: 'button',
        attrs: { 'data-key': `tab-${tab}`, 'aria-pressed': String(tab === this.tab) },
      },
      text,
    );
    button.onclick = () => {
      this.tab = tab;
      this.say('');
      this.refresh(true);
    };
    return button;
  }
}
