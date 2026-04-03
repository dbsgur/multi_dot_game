import { BOSS } from '../game/data';
import { fatalBlows } from '../game/foes';
import { toward } from '../game/josa';
import { MAP } from '../game/map';
import { NOT_IN_SAFE_ZONE_TEXT, NOT_VISITED_TEXT, hasVisited, whyNotTravel } from '../game/travel';
import { SAFE_ZONES, SIGNS, ZONES, type Zone, centerOf, isDangerous, zoneAt } from '../game/zones';
import { RejectCode } from '../net/protocol';
import { h } from './dom';
import { MapPen, bossMark } from './map-drawing';
import { adviceOf, drawLabels } from './map-labels';
import { type MenuContext, OFFLINE_TEXT } from './menu-context';
import { GameWindow } from './menu-window';

/** 지도가 이보다 좁으면 글자가 서로 닿는다. 큰 땅의 이름만 남기고 안전지대는 집 모양으로 그린다. */
const ROOMY_PX = 580;
/** 문마다 하나씩, 바깥을 가리키는 팻말. */
const GATES = SIGNS.filter(({ zone }) => !ZONES[zone]!.safe);
const HUNTS = ZONES.filter(({ safe }) => !safe);
/** 서버가 바로 이동을 거절한 까닭. */
const TRAVEL_REJECTS: Readonly<Record<number, string>> = {
  [RejectCode.OutOfRange]: NOT_IN_SAFE_ZONE_TEXT,
  [RejectCode.NotFound]: NOT_VISITED_TEXT,
  [RejectCode.Cooldown]: '방금 이동했습니다. 3초 뒤에 다시 갈 수 있습니다.',
};

/** 맵 전체. 내 자리와 땅마다의 권하는 환생 횟수를 보이고, 가 본 안전지대로 바로 간다. */
export class MapWindow extends GameWindow {
  private readonly ground = h('canvas', { attrs: { role: 'img' } });
  /** 움직이는 것들. 글자 위에 겹친다. */
  private readonly pins = h('canvas', { className: 'map-pins', attrs: { 'aria-hidden': 'true' } });
  private readonly board = h('div', { className: 'map-board' });
  /** 지금 들어가면 위험한 구역. */
  private dangers: ReadonlySet<Zone> = new Set();
  private drawn = '';
  /** 가겠느냐고 묻고 있는 안전지대. */
  private picked: Zone | null = null;
  /** 못 간다고 말해 둔 안전지대. 갈 수 있게 되면 그 말을 지운다. */
  private refused: Zone | null = null;
  /** 가겠다고 보내고 답을 기다리는 중. */
  private asked = false;

  /** `picture`는 맵 전체를 칠한 그림. */
  constructor(
    private readonly context: MenuContext,
    private readonly picture: HTMLCanvasElement,
    onClose: () => void,
  ) {
    super('map', '지도', onClose);
  }

  /** 서버의 답을 기다리는 중인지. */
  get waiting(): boolean {
    return this.asked;
  }

  override open(): void {
    this.picked = null;
    super.open();
  }

  /** 기다리던 답이 왔거나, 이제 오지 않는다. */
  answered(): void {
    if (!this.asked) return;
    this.asked = false;
    if (this.isOpen) this.refresh(true);
  }

  /** 서버가 거절했다. 창에 적을 이유를 돌려준다. `usual`은 다른 곳에서 쓰는 말이다. */
  rejected(code: number, usual: string): string {
    this.answered();
    const text = TRAVEL_REJECTS[code] ?? usual;
    this.say(text, 'bad');
    return text;
  }

  refresh(force = false): void {
    const { stats, self, me, visited } = this.context.world;
    if (!stats || !self) return;
    // 묻는 사이에 안전지대를 벗어났을 수 있다.
    const why = this.picked && !this.asked ? whyNotTravel(this.context.world, this.picked) : null;
    if (why) {
      this.refused = this.picked;
      this.picked = null;
      this.say(why, 'bad');
    }
    if (this.refused && whyNotTravel(this.context.world, this.refused) === null) {
      this.refused = null;
      this.say('');
    }
    const here = zoneAt(me.x, me.y)!;
    const state = JSON.stringify([stats.level, stats.max_hp, stats.def, self.rebirths, visited, here.id, this.picked?.id, this.asked]);
    const changed = force || state !== this.drawn;
    if (changed) {
      this.drawn = state;
      this.dangers = new Set(HUNTS.filter((zone) =>
        isDangerous(zone, stats.level, self.rebirths) || fatalBlows(zone, stats) !== undefined));
      this.board.replaceChildren(
        this.ground,
        ...drawLabels(this.dangers, here, (zone) => hasVisited(visited, zone), (zone) => this.pick(zone)),
        this.pins,
        ...(this.picked ? [this.question(this.picked)] : []),
      );
      this.render(h('div', { className: 'map-layout' }, this.board, this.side(here)));
    }
    // 창의 크기가 바뀌어도 다시 칠한다.
    if (this.fit() || changed) this.penOn(this.ground).ground(this.picture, this.dangers);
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
    const { me, entities, boss } = this.context.world;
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

  /** 갈 수 있으면 한 번 더 묻고, 아니면 까닭을 말한다. */
  private pick(zone: Zone): void {
    if (this.asked) return;
    const why = whyNotTravel(this.context.world, zone);
    this.picked = why ? null : zone;
    this.refused = why ? zone : null;
    this.say(why ? `${zone.name}: ${why}` : '', 'bad');
    this.refresh(true);
    // 자판으로 골랐으면 그 답도 자판으로 한다.
    if (this.body.contains(document.activeElement)) this.focusOn('go');
  }

  private question(to: Zone): HTMLElement {
    const button = (key: string, text: string, className: string, run: () => void) => {
      // `disabled`로 두면 자판으로 누르던 초점을 잃는다.
      const locked = this.asked ? { 'aria-disabled': 'true', 'data-locked': '' } : {};
      const element = h(
        'button',
        { className: `button ${className}`, type: 'button', attrs: { 'data-key': key, ...locked } },
        text,
      );
      element.onclick = () => {
        if (!this.asked) run();
      };
      return element;
    };
    return h(
      'div',
      { className: 'map-question', attrs: { role: 'group', 'aria-label': '바로 이동' } },
      h('p', {}, h('strong', {}, toward(to.name)), ' 바로 이동할까요?'),
      button('go', this.asked ? '이동하는 중' : '이동하기', 'primary', () => this.go(to)),
      button('stop', '그만두기', 'plain', () => {
        this.picked = null;
        this.refresh(true);
        this.focusOn(placeKey(to));
      }),
    );
  }

  private go({ id }: Zone): void {
    this.say('');
    if (!this.context.send({ type: 'Travel', zone: id })) {
      this.say(OFFLINE_TEXT, 'bad');
      return;
    }
    this.asked = true;
    this.refresh(true);
  }

  private focusOn(key: string): void {
    this.body.querySelector<HTMLElement>(`[data-key="${key}"]`)?.focus({ preventScroll: true });
  }

  private side(here: Zone): HTMLElement {
    const { visited } = this.context.world;
    const danger = (zone: Zone) => (this.dangers.has(zone) ? [h('span', { className: 'bad' }, '위험')] : []);
    return h(
      'div',
      { className: 'map-side' },
      h('h3', {}, '안전 구역'),
      h(
        'ul',
        { className: 'map-places' },
        ...SAFE_ZONES.map((zone) => {
          const known = hasVisited(visited, zone);
          const state = known ? (here.safe ? '바로 이동' : '가 본 곳') : '안 가 본 곳';
          const button = h(
            'button',
            { className: known ? '' : 'unvisited', type: 'button', attrs: { 'data-key': placeKey(zone) } },
            h('strong', {}, zone.name),
            h('span', {}, zone === here ? '지금 여기' : state),
          );
          button.onclick = () => this.pick(zone);
          return h('li', {}, button);
        }),
      ),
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

function placeKey({ key }: Zone): string {
  return `place-${key}`;
}
