import { MAX_LEVEL, jobOf } from '../game/data';
import type { World } from '../game/world';
import { h, setText } from './dom';
import { Gauge } from './gauge';

/** 왼쪽 위의 내 이름, 레벨, 체력, 마력, 경험치. */
export class StatusPanel {
  readonly element: HTMLElement;
  private readonly name = h('strong');
  private readonly level = h('span');
  private readonly hp = new Gauge('hp', '체력');
  private readonly mp = new Gauge('mp', '마력');
  private readonly exp = new Gauge('exp', '경험치');
  private readonly online = h('span');
  private readonly ping = h('span');

  constructor() {
    this.element = h(
      'section',
      { className: 'me panel', attrs: { 'aria-label': '내 정보' } },
      h('p', {}, this.name, this.level),
      this.hp.element,
      this.mp.element,
      this.exp.element,
      h('p', { className: 'network' }, this.online, this.ping),
    );
  }

  update({ self, stats }: World, rtt: number | null): void {
    if (!self) return;
    setText(this.name, self.name);
    setText(this.ping, rtt === null ? '응답 대기' : `응답 ${rtt}ms`);
    const job = jobOf(self.job).name;
    setText(this.level, stats ? `${job} Lv.${stats.level}` : job);
    if (!stats) return;
    this.hp.set(stats.hp / stats.max_hp, `${stats.hp} / ${stats.max_hp}`);
    this.mp.set(stats.mp / stats.max_mp, `${stats.mp} / ${stats.max_mp}`);
    if (stats.level >= MAX_LEVEL) this.exp.set(1, '최고 레벨');
    else {
      const ratio = stats.exp / stats.exp_need;
      this.exp.set(ratio, `${(Math.floor(ratio * 1000) / 10).toFixed(1)}%`);
    }
  }

  setOnline(count: number): void {
    setText(this.online, `접속 ${count.toLocaleString('ko-KR')}명`);
  }
}
