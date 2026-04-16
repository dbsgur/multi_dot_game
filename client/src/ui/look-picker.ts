import { WEAPONS } from '../game/data';
import { type Worn, starterGear } from '../game/worn';
import {
  LOOK_FIELDS,
  type LookField,
  type LookParts,
  describeLook,
  packLook,
  randomLook,
  unpackLook,
} from '../game/look';
import type { Pose } from '../render/figure';
import { h, setText } from './dom';
import { HEAD, paintPerson } from './person-icon';

/** 머리를 보여 줄 때의 차림. 얼굴을 가리지 않게 염주만 든다. */
const BARE_HANDS = starterGear((WEAPONS.find(({ key }) => key === 'beads') ?? WEAPONS[0]!).id);
/** 크게 보여 주는 모습들. 앞, 옆, 뒤. */
const VIEWS: readonly Pose[] = ['down/0', 'side/0', 'up/0'];
const VIEW_ZOOM = 3;
const FACE_ZOOM = 2;

interface Choice {
  field: LookField;
  value: number;
  button: HTMLButtonElement;
  /** 머리를 고르는 단추에는 그 머리를 한 얼굴이 그려져 있다. */
  face: HTMLCanvasElement | null;
}

/**
 * 인종, 성별, 머리, 머리 색, 옷, 옷 색을 고르는 것과 고른 모습의 미리 보기.
 * 새 캐릭터를 만드는 화면과 게임 안의 겉모습 창이 함께 쓴다.
 * 단추라서 Tab으로 옮기고 Enter나 Space로 고른다. 게임 안에서는 마우스로 눌러도 걷는 키가 그대로 먹는다.
 */
export class LookPicker {
  readonly element: HTMLElement;
  private parts: LookParts;
  private readonly views = VIEWS.map(() => h('canvas', { className: 'preview', attrs: { 'aria-hidden': 'true' } }));
  private readonly shown = h('div', { className: 'look-views', attrs: { role: 'img' } }, ...this.views);
  private readonly choices: Choice[] = [];
  private readonly picked = new Map<LookField, HTMLElement>();

  /** `gear`는 미리 보기에 입힐 장비, `changed`는 고른 것이 바뀔 때마다 부른다. */
  constructor(
    look: number,
    private readonly gear: () => Worn,
    private readonly changed: (look: number) => void = () => {},
  ) {
    this.parts = unpackLook(look);
    const random = h('button', { className: 'button plain look-random', type: 'button' }, '무작위');
    random.onclick = () => this.pick(unpackLook(randomLook()));
    const rows = LOOK_FIELDS.map((field) => this.row(field));
    // 어디에 놓일지는 화면마다 달라서 스타일이 줄의 이름(`data-field`)으로 정한다.
    this.element = h('div', { className: 'look-picker' }, this.shown, ...rows.slice(0, 2), random, ...rows.slice(2));
    this.paint();
  }

  /** 서버에 보낼 값. */
  get value(): number {
    return packLook(this.parts);
  }

  set value(look: number) {
    this.parts = unpackLook(look);
    this.paint();
  }

  /** 낀 것이 바뀌었으면 미리 보기를 다시 그린다. */
  refresh(): void {
    this.paint();
  }

  private row({ key, name, options }: (typeof LOOK_FIELDS)[number]): HTMLElement {
    const picked = h('span', { className: 'look-picked' });
    this.picked.set(key, picked);
    const swatches = options.every(({ color }) => color !== undefined);
    const kind = key === 'hair' ? 'face' : swatches ? 'swatch' : 'chip';
    const buttons = options.map((option, value) => {
      const face = kind === 'face' ? h('canvas', { className: 'preview', attrs: { 'aria-hidden': 'true' } }) : null;
      const button = h(
        'button',
        {
          className: `look-${kind}`,
          type: 'button',
          title: option.name,
          attrs: { 'aria-label': option.name, 'aria-pressed': 'false' },
        },
        ...(face ? [face] : kind === 'chip' ? [option.name] : []),
      );
      if (kind === 'swatch') button.style.setProperty('--swatch', option.color!);
      button.onclick = () => this.pick({ ...this.parts, [key]: value });
      this.choices.push({ field: key, value, button, face });
      return button;
    });
    return h(
      'div',
      { className: 'look-row', attrs: { role: 'group', 'aria-label': name, 'data-field': key } },
      h('span', { className: 'look-label', attrs: { 'aria-hidden': 'true' } }, name, kind === 'chip' ? '' : ' ', picked),
      h('div', { className: `look-options ${kind}s` }, ...buttons),
    );
  }

  private pick(parts: LookParts): void {
    if (packLook(parts) === this.value) return;
    this.parts = parts;
    this.paint();
    this.changed(this.value);
  }

  private paint(): void {
    const { parts, value } = this;
    const gear = this.gear();
    this.views.forEach((view, i) => paintPerson(view, value, gear, VIEW_ZOOM, VIEWS[i]!));
    const label = `고른 겉모습: ${describeLook(value)}`;
    if (this.shown.getAttribute('aria-label') !== label) this.shown.setAttribute('aria-label', label);
    for (const { field, value: option, button, face } of this.choices) {
      const pressed = String(parts[field] === option);
      if (button.getAttribute('aria-pressed') !== pressed) button.setAttribute('aria-pressed', pressed);
      // 얼굴은 지금 고른 인종과 성별과 머리 색으로 보여 준다.
      if (face) paintPerson(face, packLook({ ...parts, hair: option }), BARE_HANDS, FACE_ZOOM, 'down/0', HEAD);
    }
    for (const { key, options } of LOOK_FIELDS) {
      const picked = this.picked.get(key)!;
      // 글자가 적힌 단추는 눌린 것만 보아도 안다.
      const named = options.every(({ color }) => color !== undefined) || key === 'hair';
      setText(picked, named ? options[parts[key]]!.name : '');
    }
  }
}
