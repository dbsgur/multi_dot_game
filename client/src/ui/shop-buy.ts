import { SHOP, kindOf } from '../game/data';
import { isExtraSlot, titleOf } from '../game/gear';
import { josa } from '../game/josa';
import {
  type ShopEntry,
  goldText,
  itemFor,
  mostBuyable,
  potionsHeld,
  whyNotBuy,
} from '../game/trade';
import type { ItemStack, Stats } from '../game/world';
import { Slot } from '../net/protocol';
import { itemIcon } from '../render/sheet';
import { actionButtons, actionsFor } from './bag-actions';
import { gearCard, gradeClass, isTooHigh, wornText } from './bag-card';
import { h } from './dom';
import { drawIcon } from './icon';
import { type MenuContext, OFFLINE_TEXT } from './menu-context';
import { walkByArrows } from './menu-grid';
import type { Tone } from './menu-window';
import { tryOn } from './try-on';

/** 산 것을 끼운 뒤에 하는 말. 이름 뒤에 붙는다. */
const PUT_ON_TEXT: Readonly<Record<number, string>> = {
  [Slot.Main]: '손에 들었습니다.',
  [Slot.Spare]: '예비 칸에 끼웠습니다.',
  [Slot.Armor]: '입었습니다.',
  [Slot.Accessory]: '끼웠습니다.',
};
/** 물약을 고르면 처음에 놓이는 수. */
const POTION_STEP = 5;
const POTION_NAMES: Readonly<Record<string, string>> = {
  hp_potion: '체력 물약',
  mp_potion: '마력 물약',
};
const POTION_TEXTS: Readonly<Record<string, string>> = {
  hp_potion: `체력을 ${SHOP.potion.heal_ratio * 100}% 채웁니다. 싸우다가 E를 누르면 씁니다.`,
  mp_potion: `마력을 ${SHOP.potion.heal_ratio * 100}% 채웁니다. 싸우다가 R을 누르면 씁니다.`,
};

interface Host {
  redraw(): void;
  say(text: string, tone?: Tone): void;
}

/** 상점의 "사기" 쪽. */
export class ShopBuy {
  /** 옷, 지금 든 종류의 무기, 나머지 무기 차례. 고르는 동안 자리가 바뀌지 않게 열 때 정한다. */
  private gear: ShopEntry[] = [];
  private picked: ShopEntry | null = null;
  private count = 1;
  /** 답을 기다리는 구매. 새 장비나 늘어난 물약이 보이면 끝난 것이다. */
  private buying: { entry: ShopEntry; held: number; uids: Set<number> } | null = null;
  /** 방금 산 장비. 바로 끼울 수 있게 단추를 함께 보이고, 끼웠으면 그렇게 말한다. */
  private bought: number | null = null;

  constructor(
    private readonly context: MenuContext,
    private readonly host: Host,
  ) {}

  reset(): void {
    const held = kindOf(this.context.world.self?.weapon ?? 0);
    const rank = (entry: ShopEntry) => {
      const { slot, id } = itemFor(entry)!;
      if (slot !== 'weapon') return 0;
      return kindOf(id) === held ? 1 : 2;
    };
    this.gear = SHOP.entries.filter(itemFor).sort((a, b) => rank(a) - rank(b));
    this.picked = null;
    this.buying = null;
    this.bought = null;
  }

  /** 산 것이 도착했는지 본다. */
  settle(): void {
    const { stats, inventory } = this.context.world;
    const { buying } = this;
    if (!buying || !stats) return;
    const { entry, held, uids } = buying;
    if (!itemFor(entry)) {
      const got = potionsHeld(entry, stats) - held;
      if (got <= 0) return;
      this.host.say(`${POTION_NAMES[entry.type]} ${got}개를 샀습니다.`, 'good');
    } else {
      const fresh = inventory.find(({ uid, item }) => item === entry.item && !uids.has(uid));
      if (!fresh) return;
      this.bought = fresh.uid;
      this.host.say(`${josa(nameOf(entry), '을', '를')} 샀습니다.`, 'good');
    }
    this.buying = null;
  }

  /** 서버가 거절했다. */
  rejected(): void {
    this.buying = null;
  }

  draw(stats: Stats): Node[] {
    const potions = SHOP.entries.filter((entry) => !itemFor(entry));
    return [
      this.shelf('물약', potions, stats),
      this.shelf('장비', this.gear, stats),
      this.detail(stats),
    ];
  }

  private shelf(label: string, entries: ShopEntry[], stats: Stats): HTMLElement {
    const shelf = h(
      'div',
      { className: 'shelf', attrs: { role: 'group', 'aria-label': label } },
      ...entries.map((entry) => this.row(entry, stats)),
    );
    walkByArrows(shelf, '.goods');
    return shelf;
  }

  private row(entry: ShopEntry, stats: Stats): HTMLElement {
    const item = itemFor(entry);
    const worn = this.context.world.inventory.find(
      (stack) => stack.slot !== Slot.Bag && stack.item === item?.id,
    );
    const poor = stats.gold < entry.price;
    const locked = item !== null && isTooHigh(item, this.context.world);
    const button = h(
      'button',
      {
        className: `goods${locked ? ' too-high' : ''}`,
        type: 'button',
        attrs: {
          'data-key': `entry-${entry.id}`,
          'aria-pressed': String(entry === this.picked),
        },
      },
      drawIcon(this.context.sheet, itemIcon(item?.key ?? entry.type), 2, 'gear-icon'),
      h(
        'span',
        {},
        h('span', { className: item ? gradeClass(item) : '' }, nameOf(entry)),
        h('span', { className: poor ? 'bad' : 'price' }, goldText(entry.price)),
        ...(worn ? [h('span', { className: 'good' }, wornText(worn)!)] : []),
        ...(locked ? [h('span', { className: 'dim' }, `${item.level}레벨부터`)] : []),
      ),
    );
    button.onclick = () => this.pick(entry);
    return button;
  }

  private pick(entry: ShopEntry): void {
    const { stats, inventory } = this.context.world;
    this.picked = entry;
    this.bought = null;
    this.count = itemFor(entry)
      ? 1
      : Math.max(1, Math.min(POTION_STEP, mostBuyable(entry, stats!, inventory)));
    this.host.say('');
    this.host.redraw();
  }

  private detail(stats: Stats): HTMLElement {
    const { picked } = this;
    if (!picked) {
      return h('div', { className: 'detail dim' }, '살 것을 고르세요. 지금 낀 것과 비교해 드립니다.');
    }
    const box = h('div', { className: 'detail', attrs: { role: 'group', 'aria-label': '고른 물건' } });
    const { inventory } = this.context.world;
    const bought = inventory.find(({ uid }) => uid === this.bought);
    const item = itemFor(picked);
    const { sheet, world } = this.context;
    // 사기 전에 꼈을 때의 모습을 본다.
    if (item) box.append(gearCard(sheet, world, bought ?? sample(item.id), ...tryOn(world, item.id)));
    else {
      box.append(
        h('p', {}, h('strong', {}, nameOf(picked)), ` 지금 ${potionsHeld(picked, stats)}개`),
        h('p', { className: 'dim' }, POTION_TEXTS[picked.type]!),
        this.stepper(picked, stats),
      );
    }
    if (bought) {
      if (bought.slot === Slot.Bag) {
        const buttons = actionButtons(actionsFor(bought, this.context.world), this.context, this.host.say);
        // 사기 단추를 누르던 자판이 바로 끼우기로 이어진다.
        buttons.querySelector('button')!.dataset['next'] = '';
        box.append(buttons);
      } else {
        const put = isExtraSlot(bought.slot) ? '추가 칸에 끼웠습니다.' : PUT_ON_TEXT[bought.slot]!;
        const text = `${josa(titleOf(bought), '을', '를')} ${put}`;
        box.append(h('p', { className: 'good', attrs: { role: 'status' } }, text));
      }
      return box;
    }
    const why = whyNotBuy(picked, this.count, stats, inventory);
    const buy = h(
      'button',
      {
        className: 'button primary',
        type: 'button',
        // `disabled`면 물약을 마지막으로 산 순간 초점을 잃고, 이어 누른 Enter가 대화창을 연다.
        attrs: { 'data-key': 'buy', 'aria-disabled': String(why !== null), ...this.context.lock.attrs },
      },
      `${goldText(picked.price * this.count)}에 사기`,
    );
    buy.onclick = () => this.buy();
    box.append(
      ...(why ? [h('p', { className: 'bad', attrs: { role: 'status' } }, why)] : []),
      h('div', { className: 'window-actions' }, buy),
    );
    return box;
  }

  private stepper(entry: ShopEntry, stats: Stats): HTMLElement {
    const most = Math.max(1, mostBuyable(entry, stats, this.context.world.inventory));
    const set = (key: string, text: string, label: string, count: number) => {
      const next = Math.max(1, Math.min(most, count));
      const button = h(
        'button',
        {
          className: 'button plain',
          type: 'button',
          attrs: {
            'aria-label': label,
            'data-key': `count-${key}`,
            'aria-disabled': String(next === this.count),
          },
        },
        text,
      );
      button.onclick = () => {
        this.count = next;
        this.host.redraw();
      };
      return button;
    };
    return h(
      'div',
      { className: 'stepper', attrs: { role: 'group', 'aria-label': '살 개수' } },
      set('less', '−', '하나 줄이기', this.count - 1),
      h('output', {}, `${this.count}개`),
      set('more', '+', '하나 늘리기', this.count + 1),
      set('ten', '+10', '열 개 늘리기', this.count + 10),
      set('most', '최대', `살 수 있는 만큼 ${most}개`, most),
    );
  }

  private buy(): void {
    const { stats, inventory } = this.context.world;
    const { picked: entry, count } = this;
    if (!entry || !stats || this.buying || this.context.lock.locked) return;
    if (whyNotBuy(entry, count, stats, inventory)) return;
    if (!this.context.send({ type: 'Buy', entry: entry.id, count })) {
      this.host.say(OFFLINE_TEXT, 'bad');
      return;
    }
    const uids = new Set(inventory.map(({ uid }) => uid));
    this.buying = { entry, held: itemFor(entry) ? 0 : potionsHeld(entry, stats), uids };
    this.host.say('');
  }
}

function nameOf(entry: ShopEntry): string {
  return itemFor(entry)?.name ?? POTION_NAMES[entry.type]!;
}

/** 아직 갖지 않은 새 물건. 가방에 있는 것처럼 비교해 보여 준다. */
function sample(item: number): ItemStack {
  return { uid: 0, item, plus: 0, slot: Slot.Bag };
}
