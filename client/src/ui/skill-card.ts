import { type Skill, type SkillEffect, isMove, isUltimate, unlockOf } from '../game/data';
import { type Focus, ultimateProgress } from '../game/focus';
import { percentOf, percentText } from '../game/gear';
import { cooldownOf } from '../game/rebirth';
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
  /** 쓰기 전에 꼭 알아야 할 것. */
  warning?: string | null;
  /** 잠겨 있으면 여는 조건. 필살기는 두 줄이다. */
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

  show(anchor: HTMLElement, { title, key, desc, power = [], facts, warning, lock }: CardText): void {
    const { element } = this;
    const content = [title, key, desc, ...power, facts, warning, lock].join('\n');
    if (content !== this.shown) {
      this.shown = content;
      element.replaceChildren(
        h('p', { className: 'skill-card-title' }, h('strong', {}, title), h('kbd', {}, key)),
        h('p', {}, desc),
        ...(power.length > 0 ? [powerLine(power)] : []),
        h('p', { className: 'skill-card-facts' }, facts),
        ...(warning ? [h('p', { className: 'skill-card-warning' }, warning)] : []),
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

/** 이름과 값이 줄이 바뀌며 떨어지지 않게 하나씩 묶는다. 괄호는 길어서 다음 줄로 넘어갈 수 있게 한다. */
function powerLine(power: readonly string[]): HTMLElement {
  const parts = (value: string) => value.split(/ (?=\()/).flatMap((part) => [' ', h('span', {}, part)]).slice(1);
  const values = power.flatMap((value) => [' · ', ...parts(value)]).slice(1);
  return h('p', { className: 'skill-card-power' }, '지금 ', ...values);
}

/** 이 스킬을 지금 쓰면 나오는 값. ["피해 214 × 2번 (방어력을 빼기 전)"] */
export function powerOfSkill(skill: Skill, caster: Caster): string[] {
  const { hits, effects, lasts_ms } = skill;
  const count = lasts_ms === undefined ? hits : lasts_ms / 1000;
  const times = count > 1 ? ` × ${count}번` : '';
  const note = lasts_ms === undefined ? '방어력을 빼기 전' : '1초마다, 방어력을 빼기 전';
  return [
    ...(hits > 0 ? [`피해 ${blowOf(skill, caster)}${times} (${note})`] : []),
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

/** "마력 5 · 재사용 3초 (원래 4초) · 사거리 2칸". 이동 스킬은 끝이 "4칸 이동"이다. `boon`은 이 스킬의 무기로 고른 재사용 은혜의 횟수. */
export function factsOf(skill: Skill, boon: number): string {
  const { mp, cooldown_ms, target, range, shape, size } = skill;
  const cooldown = cooldownOf(skill, boon);
  const usual = cooldown < cooldown_ms ? ` (원래 ${cooldown_ms / 1000}초)` : '';
  const mine = shape === 'screen' ? '화면 전체' : size > 0 ? `내 둘레 ${size}칸` : '나에게';
  const reach =
    isMove(skill)
      ? `${shape === 'backstep' ? '뒤로 ' : ''}${size}칸 이동`
      : target === 'self'
      ? mine
      : `사거리 ${range}칸${shape === 'circle' && size > 0 ? `, 대상 둘레 ${size}칸` : ''}`;
  return [`마력 ${mp}`, `재사용 ${cooldown / 1000}초${usual}`, reach].join(' · ');
}

/** 쓰면 내 체력이 줄어드는 스킬이면 그 말. */
export function costText({ hp_left }: Skill): string | null {
  return hp_left === undefined ? null : `쓰면 체력이 ${hp_left * 100}%로 떨어집니다`;
}

/** 전념으로 여는 칸에는 지금 상태를 함께 적는다. `focusText`는 바로 다음에 열릴 칸에만 있다. */
export function lockSentence(skill: Skill, lock: string, focusText: string | null, focus: Focus): string {
  const unlock = unlockOf(skill);
  if (unlock.by === 'level') return `${unlock.level}레벨에 열림`;
  if (focusText) return `${lock}: ${focusText}`;
  return isUltimate(skill) ? `${lock}\n${ultimateProgress(focus, skill.weapon)}` : lock;
}
