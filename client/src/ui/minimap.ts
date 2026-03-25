import type { WorldMap } from '../game/map';
import type { Npc } from '../game/npcs';
import { distance } from '../game/targeting';
import type { World } from '../game/world';
import { centerOf, homeOf, zoneAt, zoneDetail } from '../game/zones';
import { h, setText } from './dom';
import { ME, MapPen, bossMark } from './map-drawing';
import { keepFocusOnClick } from './menu-window';

/** 보이는 칸 수. 한 칸이 1픽셀이고 내가 한가운데에 있다. */
const SIZE = 128;
/** 이보다 멀면 테두리에 어느 쪽인지만 표시한다. */
const EDGE = SIZE / 2 - 7;

/** 내 둘레의 지도. 누르면 큰 지도가 열린다. */
export class Minimap {
  readonly element: HTMLElement;
  private readonly canvas = h('canvas', {
    width: SIZE,
    height: SIZE,
    attrs: { role: 'img', 'aria-label': '지도' },
  });
  private readonly zoneName = h('strong');
  private readonly detail = h('span');
  private readonly position = h('span');
  private readonly npcs: readonly Npc[];

  /** `picture`는 맵 전체를 칠한 그림. */
  constructor(
    map: WorldMap,
    private readonly picture: HTMLCanvasElement,
    openMap: () => void,
  ) {
    this.npcs = map.npcs.all;
    const open = h(
      'button',
      {
        className: 'minimap-open',
        type: 'button',
        title: '큰 지도 (M)',
        attrs: { 'aria-label': '큰 지도', 'aria-keyshortcuts': 'M' },
      },
      this.canvas,
      h('kbd', { attrs: { 'aria-hidden': 'true' } }, 'M'),
    );
    open.onclick = openMap;
    this.element = h(
      'section',
      { className: 'minimap panel', attrs: { 'aria-label': '지도' } },
      open,
      h('p', {}, this.zoneName, this.detail, this.position),
    );
    keepFocusOnClick(this.element);
  }

  update({ me, entities, boss }: World): void {
    const zone = zoneAt(me.x, me.y)!;
    setText(this.zoneName, zone.name);
    setText(this.detail, zoneDetail(zone));
    setText(this.position, `${me.x}, ${me.y}`);

    const pen = new MapPen(this.canvas.getContext('2d')!, me.x - SIZE / 2, me.y - SIZE / 2);
    pen.ground(this.picture);
    for (const { kind, motion } of entities.values()) if (kind === 'monster') pen.monster(motion);
    for (const { kind, motion } of entities.values()) if (kind === 'player') pen.dot(motion, 2, '#fbf5e3');
    // 사람이 몰려 있어도 찾아갈 수 있게 그 위에 찍는다.
    for (const npc of this.npcs) pen.dot(npc, 4, '#92cfad');
    const home = centerOf(homeOf(me.x, me.y));
    if (distance(me, home) > EDGE) pen.home(pulledIn(me, home));
    const { spot, isAlive } = bossMark(boss);
    pen.boss(pulledIn(me, spot), isAlive);
    pen.dot(me, 4, ME);
  }
}

interface Spot {
  x: number;
  y: number;
}

/** 보이지 않을 만큼 멀면 그쪽 테두리로 당긴 자리. */
function pulledIn(me: Spot, to: Spot): Spot {
  const near = Math.min(1, EDGE / distance(me, to));
  return { x: me.x + (to.x - me.x) * near, y: me.y + (to.y - me.y) * near };
}
