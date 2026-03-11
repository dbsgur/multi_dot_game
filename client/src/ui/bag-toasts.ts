import { BAG, ITEMS } from '../game/data';
import { bagOf, titleOf } from '../game/gear';
import { josa } from '../game/josa';
import { goldText } from '../game/trade';
import type { ItemStack } from '../game/world';
import type { ServerMsgOf } from '../net/protocol';
import { type Sheet, itemIcon } from '../render/sheet';
import { gradeClass } from './bag-card';
import { h } from './dom';
import { drawIcon } from './icon';

const SHOW_MS = 5000;
/** 희귀는 자주 나오지 않으니 오래 보여 준다. */
const RARE_SHOW_MS = 12_000;
const MAX_TOASTS = 5;
/** 자리가 모자라면 먼저 치우는 소식. */
const COMMON = 'toast-common';
const QUESTION = 'toast-ask';

/** 얻은 장비, 저절로 팔린 것처럼 지나가는 소식. 자리가 모자라면 흔한 것부터 사라진다. */
export class Toasts {
  readonly element = h('ul', {
    className: 'toasts',
    attrs: { 'aria-live': 'polite', 'aria-label': '알림' },
  });
  private crowded = false;

  constructor(private readonly sheet: Sheet) {}

  loot({ item }: Pick<ServerMsgOf<'Loot'>, 'item'>): void {
    const found = ITEMS.get(item);
    if (!found) return;
    const rare = found.grade === 2;
    this.add(
      rare ? RARE_SHOW_MS : SHOW_MS,
      rare ? 'toast-rare' : COMMON,
      drawIcon(this.sheet, itemIcon(found.key), 2, 'gear-icon'),
      h('p', {}, h('strong', { className: gradeClass(found) }, found.name), ' 얻음'),
    );
  }

  autoSold({ item, plus, gold }: ServerMsgOf<'AutoSold'>): void {
    const name = titleOf({ item, plus });
    this.add(
      SHOW_MS,
      'toast-warning',
      h('p', {}, `가방이 가득 차 ${josa(name, '을', '를')} ${goldText(gold)}에 팔았습니다.`),
    );
  }

  /** 27칸이 된 순간 한 번만 알린다. 비웠다가 다시 차면 또 알린다. */
  checkBag(items: readonly ItemStack[]): void {
    const count = bagOf(items).length;
    const crowded = count >= BAG.warnAt;
    if (crowded && !this.crowded) {
      this.add(
        SHOW_MS,
        'toast-warning',
        h('p', {}, `가방이 거의 찼습니다. (${count}/${BAG.size}) 마을 상점에서 팔 수 있습니다.`),
      );
    }
    this.crowded = crowded;
  }

  /** 답을 기다리는 소식. 단추를 누르거나 시간이 지나면 사라진다. */
  ask(text: string, ms: number, answers: { label: string; run?: () => void }[]): void {
    const buttons = answers.map(({ label, run }, index) => {
      const button = h(
        'button',
        { className: index === 0 ? 'button primary' : 'button plain', type: 'button' },
        label,
      );
      button.onclick = () => {
        toast.remove();
        run?.();
      };
      return button;
    });
    const toast = this.add(
      ms,
      QUESTION,
      h('p', {}, text),
      h('div', { className: 'window-actions' }, ...buttons),
    );
  }

  /** 물어본 일을 이미 하고 있으니 물음을 거둔다. */
  answered(): void {
    this.element.querySelector(`.${QUESTION}`)?.remove();
  }

  private add(ms: number, className: string, ...children: Node[]): HTMLElement {
    const toast = h('li', { className: `panel ${className}` }, ...children);
    this.element.append(toast);
    while (this.element.childElementCount > MAX_TOASTS) {
      (this.element.querySelector(`.${COMMON}`) ?? this.element.firstElementChild!).remove();
    }
    setTimeout(() => toast.remove(), ms);
    return toast;
  }
}
