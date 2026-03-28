import type { Combat } from '../game/combat';
import { BOSS } from '../game/data';
import { foeTag } from '../game/foes';
import type { World } from '../game/world';
import type { Sheet } from '../render/sheet';
import { h, setText } from './dom';
import { Gauge } from './gauge';
import { StatusRow } from './status-row';

/** 고른 몬스터와, 치유하려고 고른 사람. */
export class TargetPanel {
  readonly element: HTMLElement;
  private readonly name = h('strong');
  private readonly level = h('span');
  private readonly hp = new Gauge('foe', '체력');
  private readonly statuses: StatusRow;
  private readonly foe: HTMLElement;
  private readonly allyName = h('strong');
  private readonly allyHp = new Gauge('hp', '체력');
  private readonly ally: HTMLElement;

  constructor(sheet: Sheet) {
    this.statuses = new StatusRow(sheet);
    this.foe = h(
      'section',
      { className: 'target panel', hidden: true, attrs: { 'aria-label': '대상' } },
      h('p', {}, this.name, this.level),
      this.hp.element,
      this.statuses.element,
    );
    this.ally = h(
      'section',
      { className: 'target ally panel', hidden: true, attrs: { 'aria-label': '치유할 사람' } },
      h('p', {}, this.allyName, h('span', {}, '치유할 사람')),
      this.allyHp.element,
    );
    this.element = h('div', { className: 'targets' }, this.foe, this.ally);
  }

  update({ self }: World, { target, ally }: Combat, now: number): void {
    // 보스는 따로 큰 막대로 보여 준다.
    const foe = target?.race.id === BOSS.id ? null : target;
    this.foe.hidden = foe === null;
    if (foe) {
      setText(this.name, foe.name);
      setText(this.level, foeTag(foe.race));
      this.hp.set(foe.hpPct / 100, `${foe.hpPct}%`);
      this.statuses.update(foe.statuses.active(now), now);
    }
    this.ally.hidden = ally === null;
    if (!ally) return;
    setText(this.allyName, ally === self ? '나' : ally.name);
    this.allyHp.set(ally.hpPct / 100, `${ally.hpPct}%`);
  }
}
