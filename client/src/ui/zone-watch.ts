import type { World } from '../game/world';
import { ZONES, isDangerous, zoneIndexAt } from '../game/zones';
import type { Banner } from './banner';

/** 경계를 오가며 싸울 때 같은 이름이 거듭 뜨지 않게 한다. */
const REPEAT_MS = 20_000;

/** 새 구역에 들어가면 이름과 레벨을 알린다. */
export class ZoneWatch {
  private current = -1;
  private readonly shownAt = ZONES.map(() => -Infinity);

  constructor(private readonly banner: Banner) {}

  update({ me, stats }: World, now: number): void {
    const index = zoneIndexAt(me.x, me.y);
    if (!stats || index === this.current) return;
    this.current = index;
    if (now - this.shownAt[index]! < REPEAT_MS) return;
    this.shownAt[index] = now;
    const zone = ZONES[index]!;
    if (isDangerous(zone, stats.level)) {
      this.banner.show('danger', zone.name, zone.detail, `지금 레벨 ${stats.level}에는 위험합니다.`);
    } else this.banner.show('zone', zone.name, zone.detail);
  }
}
