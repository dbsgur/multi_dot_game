import type { Combat, Cooldown } from '../game/combat';
import { type Skill, jobOf, skillsOf } from '../game/data';
import type { World } from '../game/world';
import { type Sheet, skillIcon, weaponIcon } from '../render/sheet';
import { h, setText } from './dom';
import { drawIcon } from './icon';

const ICON_ZOOM = 2;

export interface SkillBarActions {
  /** 공격 단추를 누르고 있는 동안. */
  holdAttack(held: boolean): void;
  skill(slot: number): void;
}

/** 아래 가운데의 공격과 스킬 단추. 자판과 똑같이 동작한다. */
export class SkillBar {
  readonly element: HTMLElement;
  private readonly buttons: SkillButton[];

  constructor(sheet: Sheet, job: number, actions: SkillBarActions) {
    this.buttons = skillsOf(job).map((skill) => new SkillButton(sheet, skill, actions));
    this.element = h(
      'section',
      { className: 'skills', attrs: { 'aria-label': '공격과 스킬' } },
      attackButton(sheet, job, actions),
      ...this.buttons.map(({ element }) => element),
    );
    // 단추를 누른 뒤에 Space가 그 단추를 또 누르지 않게 초점을 옮기지 않는다.
    this.element.addEventListener('mousedown', (event) => event.preventDefault());
  }

  update({ stats }: World, { cooldowns }: Combat, now: number): void {
    if (!stats) return;
    this.buttons.forEach((button, slot) =>
      button.update(stats.level, stats.mp, cooldowns[slot] ?? null, now),
    );
  }
}

function attackButton(sheet: Sheet, job: number, { holdAttack }: SkillBarActions): HTMLElement {
  const { name, range } = jobOf(job);
  const button = h(
    'button',
    {
      className: 'skill',
      type: 'button',
      title: `기본 공격 (Space)\n사거리 ${range}칸`,
      attrs: { 'aria-label': `${name} 기본 공격`, 'aria-keyshortcuts': 'Space' },
    },
    drawIcon(sheet, weaponIcon(job), ICON_ZOOM, 'skill-icon'),
    h('span', { className: 'skill-key' }, 'Space'),
  );
  const release = () => holdAttack(false);
  button.addEventListener('pointerdown', (event) => {
    if (event.button === 0) holdAttack(true);
  });
  button.addEventListener('pointerup', release);
  button.addEventListener('pointerleave', release);
  button.addEventListener('pointercancel', release);
  // 자판으로 단추를 누르면 pointer 이벤트 없이 click만 온다.
  button.addEventListener('click', ({ detail }) => {
    if (detail !== 0) return;
    holdAttack(true);
    release();
  });
  return button;
}

class SkillButton {
  readonly element: HTMLButtonElement;
  private readonly cover = h('span', { className: 'skill-cover' });
  private readonly seconds = h('span', { className: 'skill-seconds' });
  private readonly lock = h('span', { className: 'skill-lock' });
  private sweep: { cooldown: Cooldown; animation: Animation } | null = null;

  constructor(
    sheet: Sheet,
    private readonly skill: Skill,
    { skill: use }: SkillBarActions,
  ) {
    const { name, desc, mp, slot } = skill;
    const key = String(slot + 1);
    this.element = h(
      'button',
      {
        className: 'skill',
        type: 'button',
        title: `${name} (${key})\n${desc}\n마력 ${mp}`,
        attrs: { 'aria-keyshortcuts': key },
      },
      drawIcon(sheet, skillIcon(skill.key), ICON_ZOOM, 'skill-icon'),
      this.cover,
      this.seconds,
      this.lock,
      h('span', { className: 'skill-key' }, key),
      h('span', { className: 'skill-cost' }, String(mp)),
    );
    setText(this.lock, `Lv.${skill.level}`);
    this.element.onclick = () => use(slot);
  }

  update(level: number, mp: number, cooldown: Cooldown | null, now: number): void {
    const { element, skill } = this;
    const locked = level < skill.level;
    const left = cooldown ? cooldown.start + cooldown.ms - now : 0;
    element.classList.toggle('locked', locked);
    element.classList.toggle('poor', !locked && mp < skill.mp);
    setText(this.seconds, left > 0 ? String(Math.ceil(left / 1000)) : '');
    this.animate(left > 0 ? cooldown : null, left);
    const state = locked ? `, 레벨 ${skill.level}에 배움` : left > 0 ? ', 재사용 대기 중' : '';
    const label = `${skill.name}, 마력 ${skill.mp}${state}`;
    if (element.getAttribute('aria-label') !== label) {
      element.setAttribute('aria-label', label);
      element.setAttribute('aria-disabled', String(state !== ''));
    }
  }

  /** 남은 시간만큼 덮개가 내려간다. 매 프레임 고치지 않고 브라우저에 맡긴다. */
  private animate(cooldown: Cooldown | null, left: number): void {
    if (this.sweep?.cooldown === cooldown || (!this.sweep && !cooldown)) return;
    this.sweep?.animation.cancel();
    this.sweep = cooldown && {
      cooldown,
      animation: this.cover.animate(
        [{ transform: `scaleY(${left / cooldown.ms})` }, { transform: 'scaleY(0)' }],
        { duration: left },
      ),
    };
  }
}
