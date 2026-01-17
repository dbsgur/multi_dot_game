import type { Monster } from '../game/world';
import { h, setText } from './dom';
import { Gauge } from './gauge';

export class TargetPanel {
  readonly element: HTMLElement;
  private readonly name = h('strong');
  private readonly level = h('span');
  private readonly hp = new Gauge('foe', '체력');

  constructor() {
    this.element = h(
      'section',
      { className: 'target panel', hidden: true, attrs: { 'aria-label': '대상' } },
      h('p', {}, this.name, this.level),
      this.hp.element,
    );
  }

  update(target: Monster | null): void {
    this.element.hidden = target === null;
    if (!target) return;
    setText(this.name, target.name);
    setText(this.level, `Lv.${target.level}`);
    this.hp.set(target.hpPct / 100, `${target.hpPct}%`);
  }
}
