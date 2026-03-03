import type { World } from '../game/world';
import { h } from './dom';
import { OFFLINE_TEXT } from './menu-context';
import { GameWindow } from './menu-window';

/** `docs/accounts.md`의 한도. */
const MAX_BLOCKED = 100;

interface BlockedActions {
  /** 보내지 못했으면 false. */
  unblock(name: string): boolean;
  report(name: string): void;
}

export class BlockedWindow extends GameWindow {
  private drawn: readonly string[] | null = null;

  constructor(
    private readonly world: World,
    private readonly actions: BlockedActions,
    onClose: () => void,
  ) {
    super('blocked', '차단한 사람', onClose);
  }

  refresh(force = false): void {
    const { blocked } = this.world;
    if (!force && blocked === this.drawn) return;
    this.drawn = blocked;
    if (blocked.length === 0) {
      this.render(
        h('p', { className: 'dim' }, '차단한 사람이 없습니다. 대화창에서 이름을 누르면 차단할 수 있습니다.'),
      );
      return;
    }
    this.render(
      h('p', { className: 'dim' }, `${blocked.length} / ${MAX_BLOCKED}명. 이 사람들의 말이 보이지 않습니다.`),
      h(
        'ul',
        { className: 'people' },
        ...blocked.map((name) => {
          // 차단하면 대화창에서 이름이 사라져, 신고할 곳이 여기뿐이다.
          const report = this.button('신고', `${name} 신고`, `report-${name}`);
          report.onclick = () => this.actions.report(name);
          const free = this.button('풀기', `${name} 차단 풀기`, `free-${name}`);
          free.onclick = () => {
            if (!this.actions.unblock(name)) this.say(OFFLINE_TEXT, 'bad');
          };
          return h('li', {}, h('span', {}, name), report, free);
        }),
      ),
    );
  }

  private button(text: string, label: string, key: string): HTMLButtonElement {
    const attrs = { 'aria-label': label, 'data-key': key };
    return h('button', { className: 'button plain', type: 'button', attrs }, text);
  }
}
