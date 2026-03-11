import { BAG, MAX_LEVEL, kindOf } from '../game/data';
import { bagOf } from '../game/gear';
import type { World } from '../game/world';
import { Dir } from '../net/protocol';
import { type Sheet, playerName, uiIcon } from '../render/sheet';
import { h, setText } from './dom';
import { drawIcon } from './icon';
import { keepFocusOnClick } from './menu-window';

interface BarActions {
  bag(): void;
  account(): void;
  help(): void;
  rebirth(): void;
}

/** 지도 아래의 단추들. 자판을 몰라도 창을 열 수 있게 한다. */
export class MenuBar {
  readonly element: HTMLElement;
  private readonly bagButton: HTMLButtonElement;
  private readonly rebirthButton: HTMLButtonElement;
  private readonly count = h('span', { className: 'menu-count' });
  private readonly face = h('span', { className: 'menu-face' });
  private shownWeapon = -1;

  constructor(
    private readonly sheet: Sheet,
    actions: BarActions,
  ) {
    const button = (name: string, key: string, run: () => void, ...content: Node[]) => {
      const element = h(
        'button',
        {
          className: 'menu-button panel',
          type: 'button',
          title: `${name} (${key})`,
          attrs: { 'aria-label': name, 'aria-keyshortcuts': key },
        },
        ...content,
        h('kbd', { attrs: { 'aria-hidden': 'true' } }, key),
      );
      element.onclick = run;
      return element;
    };
    this.bagButton = button(
      '가방', 'I', actions.bag, drawIcon(sheet, uiIcon('bag'), 2, 'gear-icon'), this.count,
    );
    this.rebirthButton = button(
      '환생', 'O', actions.rebirth, drawIcon(sheet, uiIcon('focus'), 2, 'gear-icon'),
    );
    this.element = h(
      'nav',
      { className: 'menu-bar', attrs: { 'aria-label': '메뉴' } },
      this.bagButton,
      button('내 계정', 'P', actions.account, this.face),
      button('도움말', 'H', actions.help, h('span', { className: 'menu-mark' }, '?')),
      this.rebirthButton,
    );
    keepFocusOnClick(this.element);
  }

  /** `fresh`면 새로 얻은 장비가 있다. */
  update({ inventory, self, stats }: World, fresh: boolean): void {
    // 아직 멀었으면 단추가 있을 까닭이 없다. 자판으로는 언제나 열린다.
    this.rebirthButton.hidden = !self || (self.rebirths === 0 && (stats?.level ?? 1) < MAX_LEVEL);
    const count = bagOf(inventory).length;
    const crowded = count >= BAG.warnAt;
    setText(this.count, crowded ? `${count}` : '');
    this.bagButton.classList.toggle('crowded', crowded);
    this.bagButton.classList.toggle('fresh', fresh);
    const label = `가방${fresh ? ', 새 장비 있음' : ''}${crowded ? `, ${BAG.size}칸 중 ${count}칸 참` : ''}`;
    if (this.bagButton.getAttribute('aria-label') !== label) {
      this.bagButton.setAttribute('aria-label', label);
    }
    if (!self || self.weapon === this.shownWeapon) return;
    this.shownWeapon = self.weapon;
    const face = playerName(kindOf(self.weapon), Dir.Down, 0);
    this.face.replaceChildren(drawIcon(this.sheet, face, 2, 'gear-icon'));
  }
}
