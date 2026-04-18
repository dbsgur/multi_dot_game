import { ROLES, SKILL_KEYS, WEAPONS, type Weapon, skillsOf, weaponOf } from '../game/data';
import { type Sheet, skillIcon } from '../render/sheet';
import { h } from './dom';
import { drawIcon } from './icon';
import { starterGear } from '../game/worn';
import { drawPerson, paintPerson } from './person-icon';

/** 처음부터 쓸 수 있는 스킬의 수. */
const FIRST_SKILLS = 2;
/** `weapons.json`의 표시 가운데 덧붙일 말이 있는 것. */
const TAG_NOTES: Readonly<Record<string, string>> = {
  '함께할 때 좋음': '혼자 사냥은 느립니다',
};
const DEFAULT = WEAPONS.find(({ tag }) => tag === '처음이면 추천') ?? WEAPONS[0]!;

/** 역할별로 늘어놓은 무기 아홉과, 고른 무기의 설명. */
export class WeaponPicker {
  readonly element: HTMLElement;
  private readonly detail = h('div', { className: 'weapon-detail', attrs: { 'aria-live': 'polite' } });
  private picked: Weapon = DEFAULT;
  /** 무기마다 그 무기를 든 내 모습. */
  private readonly faces = new Map<number, HTMLCanvasElement>();

  /** `look`은 지금 고른 모습. `changed`는 무기를 바꿔 고를 때마다 부른다. */
  constructor(
    private readonly sheet: Sheet,
    private readonly look: () => number,
    private readonly changed: () => void = () => {},
  ) {
    const roles = Object.entries(ROLES).map(([role, name]) =>
      h(
        'div',
        { className: 'weapon-role', attrs: { role: 'group', 'aria-label': name } },
        h('span', { className: 'dim', attrs: { 'aria-hidden': 'true' } }, name),
        h(
          'div',
          { className: 'weapon-row' },
          ...WEAPONS.filter((weapon) => weapon.role === role).map((weapon) => this.card(weapon)),
        ),
      ),
    );
    this.element = h(
      'fieldset',
      { className: 'weapons' },
      h(
        'legend',
        { className: 'field-label' },
        '무기 ',
        h('span', { className: 'dim' }, '게임 안에서 언제든 바꿀 수 있습니다'),
      ),
      h('div', { className: 'weapon-choice' }, h('div', { className: 'weapon-roles' }, ...roles), this.detail),
    );
    this.describe();
  }

  /** 고른 무기의 종류. */
  get value(): number {
    return this.picked.id;
  }

  /** 모습이 바뀌었으면 무기를 든 그림들을 다시 그린다. */
  repaint(): void {
    for (const [id, face] of this.faces) paintPerson(face, this.look(), starterGear(id), 2);
    this.describe();
  }

  private card(weapon: Weapon): HTMLElement {
    const { id, name, tag } = weapon;
    const input = h('input', {
      type: 'radio', name: 'weapon', value: String(id), defaultChecked: weapon === this.picked,
    });
    input.onchange = () => {
      this.picked = weapon;
      this.describe();
      this.changed();
    };
    const face = drawPerson(this.look(), starterGear(id), 2, 'preview');
    this.faces.set(id, face);
    return h(
      'label',
      { className: 'weapon' },
      input,
      face,
      h('span', {}, name),
      ...(tag === DEFAULT.tag ? [h('span', { className: 'weapon-mark' }, '추천')] : []),
    );
  }

  private describe(): void {
    const { id, name, role, tag, desc } = weaponOf(this.picked.id);
    const note = tag === null ? undefined : TAG_NOTES[tag];
    this.detail.replaceChildren(
      h(
        'div',
        { className: 'weapon-title' },
        drawPerson(this.look(), starterGear(id), 3, 'preview'),
        h(
          'div',
          {},
          h('strong', {}, name),
          h('span', { className: 'dim' }, ` ${ROLES[role]}`),
          ...(tag === null
            ? []
            : [
                h('p', { className: `weapon-tag${tag === DEFAULT.tag ? ' recommended' : ''}` }, tag),
              ]),
        ),
      ),
      h('p', {}, note ? `${desc}. ${note}.` : `${desc}.`),
      h(
        'ul',
        { attrs: { 'aria-label': '처음부터 쓰는 스킬' } },
        ...skillsOf(id)
          .slice(0, FIRST_SKILLS)
          .map((skill, index) =>
            h(
              'li',
              {},
              drawIcon(this.sheet, skillIcon(skill.key), 2, 'preview'),
              h('p', {}, h('strong', {}, `${SKILL_KEYS[index]} ${skill.name}`), h('span', {}, skill.desc)),
            ),
          ),
      ),
    );
  }
}
