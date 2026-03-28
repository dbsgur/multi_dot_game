import { fatalBlows } from '../game/foes';
import type { World } from '../game/world';
import { ZONES, isDangerous, zoneAt, zoneDetail } from '../game/zones';
import type { Banner } from './banner';

/** 경계를 오가며 싸울 때 같은 이름이 거듭 뜨지 않게 한다. */
const REPEAT_MS = 20_000;

/** 새 구역에 들어가면 이름과 알맞은 레벨이나 환생 횟수를 알린다. */
export class ZoneWatch {
  private current = -1;
  /** 마지막으로 있던 사냥터의 땅. 안전지대에 들렀다 나온 것은 땅이 바뀐 것이 아니다. */
  private realm = '';
  private readonly shownAt = ZONES.map(() => -Infinity);

  constructor(private readonly banner: Pick<Banner, 'show'>) {}

  /** 얼마 전에 띄운 이름도 다시 띄우게 한다. */
  forget(): void {
    this.shownAt.fill(-Infinity);
  }

  update({ me, self, stats }: World, now: number): void {
    const zone = zoneAt(me.x, me.y);
    if (!self || !stats || !zone || zone.id === this.current) return;
    this.current = zone.id;
    const { id, name, realm, safe, rebirths } = zone;
    const isNewRealm = !safe && realm !== this.realm;
    if (!safe) this.realm = realm;
    if (now - this.shownAt[id]! < REPEAT_MS) return;
    this.shownAt[id] = now;
    const isOuter = rebirths !== undefined;
    const title = isOuter && isNewRealm ? `${realm} · ${name}` : name;
    const isLacking = isDangerous(zone, stats.level, self.rebirths);
    const blows = fatalBlows(zone, stats);
    const details =
      isOuter && isLacking
        ? [`환생 ${rebirths}번부터 권합니다. 지금은 ${self.rebirths}번입니다.`]
        : [zoneDetail(zone)];
    if (!isOuter && isLacking) details.push(`지금 레벨 ${stats.level}에는 위험합니다.`);
    if (blows !== undefined) details.push(`몬스터에게 ${blows === 1 ? '한 ' : blows}대만 맞아도 쓰러집니다.`);
    this.banner.show(isLacking || blows !== undefined ? 'danger' : 'zone', title, ...details);
  }
}
