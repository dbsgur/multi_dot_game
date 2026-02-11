import { BAG, kindOf } from '../game/data';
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
}

/** 지도 아래의 단추들. 자판을 몰라도 창을 열 수 있게 한다. */
export class MenuBar {
  readonly element: HTMLElement;
  private readonly bagButton: HTMLButtonElement;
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
    this.element = h(
      'nav',
      { className: 'menu-bar', attrs: { 'aria-label': '메뉴' } },
      this.bagButton,
      button('내 계정', 'P', actions.account, this.face),
      button('도움말', 'H', actions.help, h('span', { className: 'menu-mark' }, '?')),
    );
    keepFocusOnClick(this.element);
  }

  /** `fresh`면 새로 얻은 장비가 있다. */
  update({ inventory, self }: World, fresh: boolean): void {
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
