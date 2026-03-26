import { MAP } from '../game/map';
import { type Rect, SAFE_ZONES, ZONES, type Zone, centerOf } from '../game/zones';
import { h } from './dom';

/** 큰 지도의 글자가 놓이는 칸. 서로와 문, 안전지대를 비켜 간다. `head`가 있으면 그 이름도 함께 적는다. */
export const ZONE_LABELS: Readonly<Record<string, readonly [x: number, y: number, head?: 'realm' | 'name']>> = {
  beginner: [128, 85],
  middle: [128, 53],
  advanced: [128, 18],
  east_1: [280, -40],
  east_2: [328, -40],
  east_3: [376, -40],
  west_1: [-24, -40],
  west_2: [-72, -40],
  west_3: [-120, -40],
  heaven: [128, -23, 'realm'],
  paradise: [128, -112, 'realm'],
  hell_west: [128, 282, 'realm'],
  hell_east: [128, 364, 'realm'],
  space_1: [128, -179, 'name'],
  space_2: [128, -249, 'name'],
  space_3: [128, -318, 'name'],
};

/** 구역이 여럿인 땅의 이름. */
const REALM_LABELS: readonly (readonly [realm: string, x: number, y: number])[] = [
  ['동양', 328, -90],
  ['서양', -72, -90],
  ['우주', -366, 128],
];

/** 알맞은 레벨이나 환생 횟수를 줄여서. */
export function adviceOf({ detail, rebirths }: Zone): string {
  return detail ?? `환생 ${rebirths}`;
}

/** 큰 지도 위의 글자들. 땅과 구역의 이름, 권하는 환생 횟수, 누르면 고르는 안전지대다. */
export function drawLabels(
  dangers: ReadonlySet<Zone>,
  here: Zone,
  isVisited: (zone: Zone) => boolean,
  pick: (zone: Zone) => void,
): HTMLElement[] {
  return [
    ...REALM_LABELS.map(([realm, x, y]) => pin('map-realm', x, y, h('b', {}, realm))),
    ...ZONES.flatMap((zone) => {
      const spot = ZONE_LABELS[zone.key];
      if (!spot) return [];
      const [x, y, head] = spot;
      const element = pin('map-zone', x, y, h('b', {}, head ? zone[head] : ''), h('span', {}, adviceOf(zone)));
      element.title = `${zone.realm} · ${zone.name}`;
      element.classList.toggle('tall', isTall(zone.rects[0]!));
      element.classList.toggle('danger', dangers.has(zone));
      return [element];
    }),
    ...SAFE_ZONES.map((zone) => {
      const { x, y } = centerOf(zone);
      // 자판과 화면 낭독기는 옆의 목록에서 같은 것을 고른다.
      const button = h('button', { type: 'button', tabIndex: -1, attrs: { 'aria-hidden': 'true' } }, zone.name);
      button.onclick = () => pick(zone);
      const element = pin('map-place', x, y, button);
      element.classList.toggle('tall', isTall(zone.rects[0]!));
      element.classList.toggle('unvisited', !isVisited(zone));
      element.classList.toggle('here', zone === here);
      return element;
    }),
  ];
}

/** 폭이 좁은 구역에서는 줄을 바꿔 적는다. */
function isTall([left, top, right, bottom]: Rect): boolean {
  return bottom - top > right - left;
}

function pin(className: string, x: number, y: number, ...children: Node[]): HTMLElement {
  const element = h('span', { className: `map-pin ${className}` }, ...children);
  element.style.left = `${((x - MAP.left) / MAP.width) * 100}%`;
  element.style.top = `${((y - MAP.top) / MAP.height) * 100}%`;
  return element;
}
