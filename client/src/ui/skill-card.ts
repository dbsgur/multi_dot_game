import { type Skill, type SkillEffect, unlockOf } from '../game/data';
import { percentOf, percentText } from '../game/gear';
import { type Caster, blowOf, overTimeOf, ratioOf } from '../game/skill-power';
import { describeStatus } from '../game/status';
import { StatusKind } from '../net/protocol';
import { h } from './dom';

/** 칸 위에 마우스를 올리거나 자판으로 고르면 뜨는 설명. */
export interface CardText {
  title: string;
  /** 제목 옆의 키 이름. */
  key: string;
  desc: string;
  /** 지금 쓰면 나오는 값들. */
  power?: readonly string[];
  /** 수치를 늘어놓은 한 줄. */
  facts: string;
  /** 잠겨 있으면 여는 조건. */
  lock?: string | null;
}

/** 내용은 칸의 이름에도 들어 있어 화면 낭독기에는 숨긴다. */
export class SkillCard {
  readonly element = h('div', {
    className: 'skill-card panel',
    hidden: true,
    attrs: { 'aria-hidden': 'true' },
  });
  private shown = '';

  show(anchor: HTMLElement, { title, key, desc, power = [], facts, lock }: CardText): void {
    const { element } = this;
    const content = [title, key, desc, ...power, facts, lock].join('\n');
    if (content !== this.shown) {
      this.shown = content;
      element.replaceChildren(
        h('p', { className: 'skill-card-title' }, h('strong', {}, title), h('kbd', {}, key)),
        h('p', {}, desc),
        ...(power.length > 0 ? [powerLine(power)] : []),
        h('p', { className: 'skill-card-facts' }, facts),
        ...(lock ? [h('p', { className: 'skill-card-lock' }, lock)] : []),
      );
    }
    element.hidden = false;
    // 칸의 가운데에 맞추되 줄의 양 끝을 넘지 않는다.
    const room = element.offsetParent!.getBoundingClientRect();
    const slot = anchor.getBoundingClientRect();
    const left = slot.left - room.left + (slot.width - element.offsetWidth) / 2;
    const most = Math.max(0, room.width - element.offsetWidth);
    element.style.left = `${Math.round(Math.max(0, Math.min(most, left)))}px`;
  }

  hide(): void {
    this.element.hidden = true;
  }
}

/** 이름과 값이 줄이 바뀌며 떨어지지 않게 하나씩 묶는다. */
function powerLine(power: readonly string[]): HTMLElement {
  const values = power.flatMap((value) => [' · ', h('span', {}, value)]).slice(1);
  return h('p', { className: 'skill-card-power' }, '지금 ', ...values);
}

/** 이 스킬을 지금 쓰면 나오는 값. ["피해 214 × 2번 (방어력을 빼기 전)"] */
export function powerOfSkill(skill: Skill, caster: Caster): string[] {
  const { hits, effects } = skill;
  const times = hits > 1 ? ` × ${hits}번` : '';
  return [
    ...(hits > 0 ? [`피해 ${blowOf(skill, caster)}${times} (방어력을 빼기 전)`] : []),
    ...effects.filter(({ value }) => value > 0).map((effect) => effectText(skill, effect, caster)),
  ];
}

/** 걸린 효과로 보이지 않거나, 카드에서 달리 부르는 것. 나머지 이름은 `game/status.ts`에 있다. */
const EFFECT_NAMES: Readonly<Record<string, string>> = {
  heal: '체력 회복', regen: '체력 회복', mana: '마력 회복', lifesteal: '체력 흡수',
};

function effectText(skill: Skill, effect: SkillEffect, caster: Caster): string {
  const { kind } = effect;
  const name = EFFECT_NAMES[kind] ?? describeStatus(StatusKind[kind as keyof typeof StatusKind])!.name;
  const drained = overTimeOf(skill, effect, caster);
  if (drained !== null) return `1초마다 ${name} 피해 ${drained}`;
  const strength = `${name} ${percentText(percentOf(ratioOf(skill, effect, caster)))}`;
  return kind === 'regen' ? `1초마다 ${strength}` : strength;
}

/** "마력 5 · 재사용 4초 · 사거리 2칸" */
export function factsOf({ mp, cooldown_ms, target, range, shape, size }: Skill): string {
  const reach =
    target === 'self'
      ? size > 0 ? `내 둘레 ${size}칸` : '나에게'
      : `사거리 ${range}칸${shape === 'circle' && size > 0 ? `, 대상 둘레 ${size}칸` : ''}`;
  return [`마력 ${mp}`, `재사용 ${cooldown_ms / 1000}초`, reach].join(' · ');
}

/** 전념으로 여는 칸에는 지금 상태를 함께 적는다. */
export function lockSentence(skill: Skill, lock: string, focusText: string | null): string {
  const unlock = unlockOf(skill);
  if (unlock.by === 'level') return `${unlock.level}레벨에 열림`;
  return focusText ? `${lock}: ${focusText}` : lock;
}
