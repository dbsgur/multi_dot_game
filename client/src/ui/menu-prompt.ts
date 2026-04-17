import { TALK_KEY } from '../game/data';
import { h } from './dom';
import type { Npc } from '../game/npcs';
import { keepFocusOnClick } from './menu-window';

/** 말을 걸 수 있는 사람 가까이에 가면 발밑에 뜨는 단추. */
export class NpcPrompt {
  readonly element = h('button', {
    className: 'npc-prompt panel',
    type: 'button',
    hidden: true,
    attrs: { 'aria-keyshortcuts': TALK_KEY },
  });
  private npc: Npc | null = null;

  constructor(talk: (npc: Npc) => void) {
    this.element.onclick = () => {
      if (this.npc) talk(this.npc);
    };
    keepFocusOnClick(this.element);
  }

  update(npc: Npc | null): void {
    if (npc === this.npc) return;
    this.npc = npc;
    this.element.hidden = npc === null;
    if (npc) this.element.replaceChildren(h('kbd', {}, TALK_KEY), ` ${npc.name} 열기`);
  }
}
