import { MAX_LEVEL, kindOf, weaponOf } from '../game/data';
import type { World } from '../game/world';
import type { Sheet } from '../render/sheet';
import { h, setText } from './dom';
import { Gauge } from './gauge';
import { StatusRow } from './status-row';

/** 왼쪽 위의 내 이름, 무기, 레벨, 체력, 마력, 경험치와 걸린 효과. */
export class StatusPanel {
  readonly element: HTMLElement;
  private readonly name = h('strong');
  private readonly level = h('span');
  private readonly rebirths = h('p', { className: 'dim', hidden: true });
  private readonly hp = new Gauge('hp', '체력');
  private readonly mp = new Gauge('mp', '마력');
  private readonly exp = new Gauge('exp', '경험치');
  private readonly statuses: StatusRow;
  private readonly online = h('span');
  private readonly ping = h('span');

  constructor(sheet: Sheet) {
    this.statuses = new StatusRow(sheet, true);
    this.element = h(
      'section',
      { className: 'me panel', attrs: { 'aria-label': '내 정보' } },
      h('p', {}, this.name, this.level),
      this.rebirths,
      this.statuses.element,
      this.hp.element,
      this.mp.element,
      this.exp.element,
      h('p', { className: 'network' }, this.online, this.ping),
    );
  }

  update({ self, stats }: World, rtt: number | null, now: number): void {
    if (!self) return;
    setText(this.name, self.name);
    this.rebirths.hidden = self.rebirths === 0;
    setText(this.rebirths, `환생 ${self.rebirths}번`);
    setText(this.ping, rtt === null ? '응답 대기' : `응답 ${rtt}ms`);
    this.statuses.update(self.statuses.active(now), now);
    if (!stats) return;
    setText(this.level, `${weaponOf(kindOf(self.weapon)).name} Lv.${stats.level}`);
    this.hp.set(stats.hp / stats.max_hp, `${stats.hp} / ${stats.max_hp}`);
    this.mp.set(stats.mp / stats.max_mp, `${stats.mp} / ${stats.max_mp}`);
    if (stats.level >= MAX_LEVEL) this.exp.set(1, '최고 레벨, 환생 가능');
    else {
      const ratio = stats.exp / stats.exp_need;
      this.exp.set(ratio, `${(Math.floor(ratio * 1000) / 10).toFixed(1)}%`);
    }
  }

  setOnline(count: number): void {
    setText(this.online, `접속 ${count.toLocaleString('ko-KR')}명`);
  }
}
