import { BOSS } from '../game/data';
import { MAP } from '../game/map';
import type { World } from '../game/world';
import { SAFE_ZONES, SIGNS, ZONES, type Zone, centerOf, isDangerous, zoneAt } from '../game/zones';
import { h } from './dom';
import { MapPen, bossMark } from './map-drawing';
import { adviceOf, drawLabels } from './map-labels';
import { GameWindow } from './menu-window';

/** 지도가 이보다 좁으면 글자가 서로 닿는다. 큰 땅의 이름만 남기고 안전지대는 집 모양으로 그린다. */
const ROOMY_PX = 580;
/** 문마다 하나씩, 바깥을 가리키는 팻말. */
const GATES = SIGNS.filter(({ zone }) => !ZONES[zone]!.safe);
const HUNTS = ZONES.filter(({ safe }) => !safe);

/** 맵 전체. 내 자리와 땅마다의 권하는 환생 횟수를 보인다. */
export class MapWindow extends GameWindow {
  private readonly ground = h('canvas', { attrs: { role: 'img' } });
  /** 움직이는 것들. 글자 위에 겹친다. */
  private readonly pins = h('canvas', { className: 'map-pins', attrs: { 'aria-hidden': 'true' } });
  private readonly board = h('div', { className: 'map-board' });
  /** 지금 들어가면 위험한 구역. */
  private dangers: ReadonlySet<Zone> = new Set();
  private drawn = '';

  /** `picture`는 맵 전체를 칠한 그림. */
  constructor(
    private readonly world: World,
    private readonly picture: HTMLCanvasElement,
    onClose: () => void,
  ) {
    super('map', '지도', onClose);
  }

  refresh(force = false): void {
    const { stats, self, me } = this.world;
    if (!stats || !self) return;
    const state = JSON.stringify([stats.level, self.rebirths]);
    const changed = force || state !== this.drawn;
    if (changed) {
      this.drawn = state;
      this.dangers = new Set(HUNTS.filter((zone) => isDangerous(zone, stats.level, self.rebirths)));
      this.board.replaceChildren(this.ground, ...drawLabels(this.dangers), this.pins);
      this.render(h('div', { className: 'map-layout' }, this.board, this.side()));
    }
    // 창의 크기가 바뀌어도 다시 칠한다.
    if (this.fit() || changed) this.penOn(this.ground).ground(this.picture, this.dangers);
    const here = zoneAt(me.x, me.y)!;
    this.ground.setAttribute('aria-label', `맵 전체. 지금 있는 곳은 ${here.realm} ${here.name}`);
    this.drawPins();
  }

  /** 캔버스를 화면의 실제 픽셀에 맞춘다. 바뀌었으면 true. */
  private fit(): boolean {
    const { ground, pins, board } = this;
    const width = Math.round(board.clientWidth * devicePixelRatio);
    if (width === ground.width) return false;
    this.element.classList.toggle('small', this.isSmall);
    for (const canvas of [ground, pins]) {
      canvas.width = width;
      canvas.height = Math.round((width * MAP.height) / MAP.width);
    }
    return true;
  }

  private get isSmall(): boolean {
    return this.board.clientWidth < ROOMY_PX;
  }

  private penOn(canvas: HTMLCanvasElement): MapPen {
    const ctx = canvas.getContext('2d')!;
    return new MapPen(ctx, MAP.left, MAP.top, canvas.width / MAP.width, devicePixelRatio);
  }

  private drawPins(): void {
    const { pins } = this;
    const { me, entities, boss } = this.world;
    pins.getContext('2d')!.clearRect(0, 0, pins.width, pins.height);
    const pen = this.penOn(pins);
    if (this.isSmall) for (const zone of SAFE_ZONES) pen.home(centerOf(zone));
    else for (const gate of GATES) pen.gate(gate, gate.arrow);
    for (const { kind, motion } of entities.values()) if (kind === 'monster') pen.monster(motion);
    for (const { kind, motion } of entities.values()) if (kind === 'player') pen.dot(motion, 2, '#fbf5e3');
    const { spot, isAlive } = bossMark(boss);
    pen.boss(spot, isAlive);
    pen.me(me);
  }

  private side(): HTMLElement {
    const danger = (zone: Zone) => (this.dangers.has(zone) ? [h('span', { className: 'bad' }, '위험')] : []);
    return h(
      'div',
      { className: 'map-side' },
      h('h3', {}, '안전 구역'),
      h('ul', {}, ...SAFE_ZONES.map(({ name }) => h('li', {}, name))),
      h('h3', {}, '사냥터와 권하는 레벨, 환생'),
      h(
        'ul',
        { className: 'map-hunts' },
        ...HUNTS.map((zone, i) =>
          h(
            'li',
            {},
            h('span', { className: 'dim' }, zone.realm === HUNTS[i - 1]?.realm ? '' : zone.realm),
            h('strong', {}, zone.name),
            ...danger(zone),
            h('span', {}, adviceOf(zone)),
          ),
        ),
      ),
      h(
        'p',
        { className: 'map-legend' },
        ...[['me', '나'], ['boss', BOSS.name], ['gate', '문'], ['danger', '위험']].map(([kind, text]) =>
          h('span', { className: `mark-${kind}` }, text!),
        ),
      ),
    );
  }
}
