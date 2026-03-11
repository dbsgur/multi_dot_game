import { bagOf, isPrecious, itemOf, titleOf } from '../game/gear';
import { rebirthsOf } from '../game/rebirth';
import { goldText, plainOnes, saleTotal } from '../game/trade';
import type { ItemStack } from '../game/world';
import { gearSlot } from './bag-card';
import { h } from './dom';
import { type MenuContext, OFFLINE_TEXT } from './menu-context';
import { walkByArrows } from './menu-grid';
import type { Tone } from './menu-window';

/** 서버는 1초에 20개까지만 받는다. 걸으면서 팔아도 넘지 않게 나눠 보낸다. */
const SELL_EVERY_MS = 80;

interface Host {
  redraw(): void;
  say(text: string, tone?: Tone): void;
}

/** 상점의 "팔기" 쪽. 여러 개를 골라 한 번에 판다. */
export class ShopSell {
  private readonly picked = new Set<number>();
  private confirming = false;
  /** 답을 기다리는 판매. 가방에서 모두 사라지면 끝난 것이다. */
  private selling: { uids: number[]; gold: number } | null = null;

  constructor(
    private readonly context: MenuContext,
    private readonly host: Host,
  ) {}

  reset(): void {
    this.picked.clear();
    this.confirming = false;
    this.selling = null;
  }

  settle(): void {
    const { selling } = this;
    if (!selling) return;
    const held = new Set(this.context.world.inventory.map(({ uid }) => uid));
    if (selling.uids.some((uid) => held.has(uid))) return;
    this.selling = null;
    this.host.say(`${selling.uids.length}개를 팔아 ${goldText(selling.gold)}를 받았습니다.`, 'good');
  }

  rejected(): void {
    this.selling = null;
  }

  draw(): Node[] {
    const { sheet, world } = this.context;
    const bag = bagOf(world.inventory);
    const chosen = bag.filter(({ uid }) => this.picked.has(uid));
    if (this.confirming && chosen.length > 0) return [this.confirmation(chosen)];
    this.confirming = false;
    if (bag.length === 0) {
      return [h('p', { className: 'detail dim' }, '가방이 비어 있습니다. 낀 장비는 벗어야 팔 수 있습니다.')];
    }
    const grid = h(
      'div',
      { className: 'gear-grid', attrs: { role: 'group', 'aria-label': '팔 수 있는 장비' } },
      ...bag.map((stack) => {
        const button = gearSlot(sheet, world, stack, { selected: this.picked.has(stack.uid) });
        button.onclick = () => this.toggle(stack.uid);
        return button;
      }),
    );
    walkByArrows(grid, '.gear');
    // 팔고 나면 팔기 단추가 잠기고 고르던 칸도 사라진다.
    (grid.firstElementChild as HTMLElement).dataset['next'] = '';
    return [grid, this.bill(chosen)];
  }

  private toggle(uid: number): void {
    if (!this.picked.delete(uid)) this.picked.add(uid);
    this.host.say('');
    this.host.redraw();
  }

  private bill(chosen: ItemStack[]): HTMLElement {
    const { inventory, stats, boons } = this.context.world;
    const reborn = rebirthsOf(boons) > 0;
    const { plain, kept } = plainOnes(inventory, stats!.level, reborn);
    const all = h(
      'button',
      {
        className: 'button plain',
        type: 'button',
        disabled: plain.length === 0,
        attrs: { 'data-key': 'plain' },
      },
      `일반 등급 모두 고르기 (${plain.length})`,
    );
    all.onclick = () => {
      this.picked.clear();
      for (const { uid } of plain) this.picked.add(uid);
      this.host.redraw();
    };
    const sell = h(
      'button',
      {
        className: 'button primary',
        type: 'button',
        disabled: chosen.length === 0 || this.selling !== null,
        attrs: { 'data-key': 'sell', ...this.context.lock.attrs },
      },
      chosen.length === 0
        ? '팔 것을 고르세요'
        : `${chosen.length}개를 ${goldText(saleTotal(chosen))}에 팔기`,
    );
    sell.onclick = () => {
      if (this.context.lock.locked) return;
      if (chosen.some(isPrecious)) {
        this.confirming = true;
        this.host.redraw();
      } else this.sell(chosen);
    };
    const why = reborn ? '낀 것보다 좋거나 아직 못 끼는' : '낀 것보다 좋은';
    return h(
      'div',
      { className: 'detail' },
      h('div', { className: 'window-actions' }, sell, all),
      ...(kept.length > 0
        ? [h('p', { className: 'dim' }, `${why} 장비 ${kept.length}개는 뺐습니다. 팔려면 직접 고르세요.`)]
        : []),
    );
  }

  private confirmation(chosen: ItemStack[]): HTMLElement {
    const precious = chosen.filter(isPrecious);
    const yes = h(
      'button',
      { className: 'button danger', type: 'button', attrs: { 'data-key': 'sell-yes' } },
      `${chosen.length}개 모두 팔기`,
    );
    yes.onclick = () => this.sell(chosen);
    const no = h(
      'button',
      // 팔기 단추를 두 번 눌러도 팔리지 않게, 초점은 그만두기로 간다.
      { className: 'button plain', type: 'button', attrs: { 'data-key': 'sell' } },
      '그만두기',
    );
    no.onclick = () => {
      this.confirming = false;
      this.host.redraw();
    };
    return h(
      'div',
      { className: 'detail', attrs: { role: 'group', 'aria-label': '한 번 더 확인' } },
      h('p', {}, '강화했거나 희귀한 장비가 있습니다. 팔면 되찾을 수 없습니다.'),
      h(
        'ul',
        { className: 'names' },
        ...precious.map((stack) =>
          h('li', { className: `grade-${itemOf(stack)!.grade}` }, titleOf(stack)),
        ),
      ),
      h('p', {}, `모두 ${goldText(saleTotal(chosen))}`),
      h('div', { className: 'window-actions' }, no, yes),
    );
  }

  private sell(chosen: ItemStack[]): void {
    const uids = chosen.map(({ uid }) => uid);
    this.confirming = false;
    if (!this.context.send({ type: 'Sell', uid: uids[0]! })) {
      this.host.say(OFFLINE_TEXT, 'bad');
      this.host.redraw();
      return;
    }
    this.picked.clear();
    this.selling = { uids, gold: saleTotal(chosen) };
    uids.slice(1).forEach((uid, i) => {
      setTimeout(() => this.context.send({ type: 'Sell', uid }), (i + 1) * SELL_EVERY_MS);
    });
    this.host.redraw();
  }
}
