import { BOSS } from '../game/data';
import { directionTo } from '../game/direction';
import { distance } from '../game/targeting';
import type { World } from '../game/world';
import type { Sheet } from '../render/sheet';
import { h, setText } from './dom';
import { Gauge } from './gauge';
import { josa } from './josa';
import { StatusRow } from './status-row';

export const BOSS_FELL = `${josa(BOSS.name, '을', '를')} 쓰러뜨렸습니다`;

/** 함께 싸우는 사람에게 보이는 큰 체력 막대. */
export class BossPanel {
  readonly element: HTMLElement;
  private readonly hp = new Gauge('foe', '체력');
  private readonly points = h('span', {
    title: '함께 싸운 시간의 점수입니다. 다 채우면 보스가 쓰러질 때 보상을 받습니다.',
  });
  private readonly statuses: StatusRow;

  constructor(sheet: Sheet) {
    this.statuses = new StatusRow(sheet);
    this.element = h(
      'section',
      { className: 'boss panel', hidden: true, attrs: { 'aria-label': '보스' } },
      h('p', {}, h('strong', {}, BOSS.name), this.points),
      this.hp.element,
      this.statuses.element,
    );
  }

  update({ me, boss, bossPoints, entities }: World, now: number): void {
    const near = boss !== null && boss.id !== 0 && distance(me, BOSS) <= BOSS.arena_radius;
    this.element.hidden = !near;
    if (!near) return;
    const monster = entities.get(boss.id);
    const ratio = boss.hp / boss.maxHp;
    this.hp.set(ratio, `${boss.hp.toLocaleString('ko-KR')} (${Math.ceil(ratio * 100)}%)`);
    this.statuses.update(monster?.statuses.active(now) ?? [], now);
    const { points, need } = bossPoints ?? { points: 0, need: BOSS.reward_min_windows };
    setText(this.points, `점수 ${points}/${need}${points >= need ? ' 채움' : ''}`);
  }
}

/** 떠날 때가 이만큼 남으면 눈에 띄게 한다. */
const LAST_CALL_MS = 60_000;

/** 지도 아래에 늘 보이는 보스 소식. 언제 나오거나 떠나고, 어느 쪽인지. */
export class BossClock {
  readonly element: HTMLElement;
  private readonly when = h('span');
  private readonly where = h('span');

  constructor() {
    this.element = h(
      'p',
      { className: 'boss-clock', hidden: true },
      h('strong', {}, BOSS.name),
      this.when,
      this.where,
    );
  }

  update({ me, boss }: World, now: number): void {
    this.element.hidden = boss === null;
    if (!boss) return;
    const alive = boss.id !== 0;
    const left = boss.changesAt - now;
    this.element.classList.toggle('alive', alive);
    this.element.classList.toggle('leaving', alive && left < LAST_CALL_MS);
    setText(this.when, `${clockText(left)} 뒤 ${alive ? '떠남' : '등장'}`);
    const tiles = distance(me, BOSS);
    setText(this.where, tiles <= BOSS.roam_radius ? '바로 여기' : `${directionTo(me, BOSS)} ${tiles}칸`);
  }
}

/** "12:05" */
function clockText(ms: number): string {
  const seconds = Math.max(0, Math.ceil(ms / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}
