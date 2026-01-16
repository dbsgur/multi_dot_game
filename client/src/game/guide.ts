import type { World } from './world';
import { isInTown } from './zones';

export type Lesson = 'walk' | 'leave_town' | 'attack';

const WALK_TILES = 3;

/** 처음 온 사람에게 할 일을 하나씩 알려 준다. 1레벨에 경험치가 없을 때만 시작한다. */
export class Guide {
  lesson: Lesson | null = null;
  private started = false;
  private from = { x: 0, y: 0 };

  update({ me, stats }: World): void {
    if (!stats) return;
    const untouched = stats.level === 1 && stats.exp === 0;
    if (!this.started) {
      this.started = true;
      this.from = { x: me.x, y: me.y };
      if (untouched) this.lesson = 'walk';
    }
    if (!untouched) this.lesson = null;
    const walked = Math.abs(me.x - this.from.x) + Math.abs(me.y - this.from.y);
    if (this.lesson === 'walk' && walked >= WALK_TILES) this.lesson = 'leave_town';
    if (this.lesson === 'leave_town' && !isInTown(me.x, me.y)) this.lesson = 'attack';
    // 싸우다 쓰러져 마을에서 깨어나면 다시 나가는 길부터 알려 준다.
    else if (this.lesson === 'attack' && isInTown(me.x, me.y)) this.lesson = 'leave_town';
  }
}
