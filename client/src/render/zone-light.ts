import type { Pose } from '../game/motion';
import { ZONES, zoneIndexAt } from '../game/zones';
import { WHITE, blend } from './tint';

const FADE_MS = 1000;
/** 걸어서는 한 장면 사이에 이만큼 갈 수 없다. */
const JUMP_TILES = 4;

/** 구역마다 땅에 드는 빛. 걸어서 넘으면 서서히, 순간이동하면 바로 바뀐다. */
export class ZoneLight {
  private from = WHITE;
  private to = WHITE;
  private since = 0;
  private at = { x: Infinity, y: Infinity };

  /** `x`, `y`에 선 사람이 보는 빛. `calm`이면 서서히 바꾸지 않는다. */
  shine({ x, y }: Pick<Pose, 'x' | 'y'>, calm: boolean, now: number): number {
    const tint = tintAt(Math.round(x), Math.round(y));
    if (tint !== this.to) {
      this.from = this.shown(now);
      this.to = tint;
      this.since = now;
    }
    if (calm || Math.max(Math.abs(x - this.at.x), Math.abs(y - this.at.y)) > JUMP_TILES) this.from = tint;
    this.at = { x, y };
    return this.shown(now);
  }

  private shown(now: number): number {
    return blend(this.from, this.to, Math.min(1, (now - this.since) / FADE_MS));
  }
}

function tintAt(x: number, y: number): number {
  const tint = ZONES[zoneIndexAt(x, y)]?.tint;
  return tint ? Number.parseInt(tint.slice(1), 16) : WHITE;
}
