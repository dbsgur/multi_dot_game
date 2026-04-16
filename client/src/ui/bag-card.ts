import { GRADES, type Item, weaponOf } from '../game/data';
import {
  type StatLine,
  isExtraSlot,
  itemOf,
  masteryOf,
  percentText,
  rivalOf,
  statLines,
  titleOf,
} from '../game/gear';
import { HALO_STEPS, glowCss, glowOf } from '../game/gear-glow';
import { josa } from '../game/josa';
import { canWear, rebirthsOf } from '../game/rebirth';
import { goldText } from '../game/trade';
import type { ItemStack, World } from '../game/world';
import { Slot } from '../net/protocol';
import { type Sheet, itemIcon } from '../render/sheet';
import { h } from './dom';
import { drawIcon } from './icon';

const ICON_ZOOM = 2;

const WORN_TEXT: Readonly<Record<number, string>> = {
  [Slot.Main]: '들고 있음',
  [Slot.Spare]: '예비로 낌',
  [Slot.Armor]: '입고 있음',
  [Slot.Accessory]: '끼고 있음',
};

const SLOT_BADGES: Readonly<Record<number, string>> = {
  [Slot.Main]: '손',
  [Slot.Spare]: '예비',
  [Slot.Armor]: '입음',
  [Slot.Accessory]: '낌',
};

/** 지금 어디에 끼고 있는지. 가방에 있으면 undefined. */
export function wornText({ slot }: ItemStack): string | undefined {
  return isExtraSlot(slot) ? '추가 칸에 낌' : WORN_TEXT[slot];
}

function badgeOf({ slot }: ItemStack): string | undefined {
  return isExtraSlot(slot) ? '추가' : SLOT_BADGES[slot];
}

export function gradeClass({ grade }: Item): string {
  return `grade-${grade}`;
}

/** 장비 그림 한 칸. 낀 표시와 강화 수치가 함께 보인다. */
export function gearSlot(
  sheet: Sheet,
  world: World,
  stack: ItemStack,
  options: { selected?: boolean; fresh?: boolean; showWorn?: boolean } = {},
): HTMLButtonElement {
  const item = itemOf(stack)!;
  const { selected = false, fresh = false, showWorn = false } = options;
  const tooHigh = isTooHigh(item, world);
  const badge = showWorn ? badgeOf(stack) : undefined;
  const button = h(
    'button',
    {
      className: `gear ${gradeClass(item)}${tooHigh ? ' too-high' : ''}${glowClass(stack.plus)}`,
      type: 'button',
      attrs: {
        'data-key': `item-${stack.uid}`,
        'data-uid': String(stack.uid),
        'aria-label': gearLabel(world, stack, fresh),
        'aria-pressed': String(selected),
      },
    },
    drawIcon(sheet, itemIcon(item.key), ICON_ZOOM, 'gear-icon'),
    ...(badge ? [h('span', { className: 'gear-badge' }, badge)] : []),
    ...(fresh ? [h('span', { className: 'gear-fresh' })] : []),
    ...(stack.plus > 0 ? [h('span', { className: 'gear-plus' }, `+${stack.plus}`)] : []),
  );
  paintGlow(button, stack.plus);
  return button;
}

/** 강화한 장비의 칸에 붙는 이름. 테두리의 색과 오라의 색이 손에 든 무기와 같다. */
function glowClass(plus: number): string {
  const glow = glowOf(plus);
  if (!glow) return '';
  const { edge, halo } = glow;
  const last = halo?.step === HALO_STEPS.length ? ' halo-last' : '';
  return ` edge-${edge}${halo ? ` halo-${halo.color}${last}` : ''}`;
}

function paintGlow(button: HTMLElement, plus: number): void {
  const glow = glowOf(plus);
  if (!glow) return;
  const edge = glowCss(glow.edge);
  if (edge) button.style.setProperty('--edge', edge);
  if (!glow.halo) return;
  const halo = glowCss(glow.halo.color);
  if (halo) button.style.setProperty('--halo', halo);
  button.style.setProperty('--reach', `${glow.halo.reach}px`);
}

/** 그림을 볼 수 없는 사람에게 한 줄로 읽어 줄 설명. */
function gearLabel(world: World, stack: ItemStack, fresh: boolean): string {
  const item = itemOf(stack)!;
  const stats = lines(world, stack).map(({ label, value, diff, unit }) => {
    const text = `${label} ${valueText(value, unit)}`;
    return diff ? `${text}(낀 것보다 ${valueText(Math.abs(diff), unit)} ${diff > 0 ? '높음' : '낮음'})` : text;
  });
  return [
    titleOf(stack),
    ...(fresh ? ['새로 얻음'] : []),
    ...(stack.slot === Slot.Bag ? [] : [wornText(stack)!]),
    GRADES[item.grade]!,
    ...stats,
    ...(isTooHigh(item, world) ? [`${item.level}레벨부터`] : []),
  ].join(', ');
}

/**
 * 이름, 등급, 능력치와 지금 낀 것과의 차이. 창 안의 설명 칸과 말풍선이 같이 쓴다.
 * `aside`는 이름 옆에 덧붙일 것.
 */
export function gearCard(sheet: Sheet, world: World, stack: ItemStack, ...aside: Node[]): HTMLElement {
  const item = itemOf(stack)!;
  const rival = rivalOf(world.inventory, stack);
  const level = world.stats?.level ?? 1;
  return h(
    'div',
    { className: 'gear-card' },
    h(
      'div',
      { className: 'gear-card-head' },
      drawIcon(sheet, itemIcon(item.key), ICON_ZOOM, 'gear-icon'),
      h(
        'p',
        {},
        h('strong', { className: gradeClass(item) }, titleOf(stack)),
        h('span', {}, [GRADES[item.grade]!, typeText(item), wornText(stack)].filter(Boolean).join(' · ')),
      ),
      ...aside,
    ),
    h('dl', { className: 'stats' }, ...lines(world, stack).flatMap(statRow)),
    ...(rival
      ? [h('p', { className: 'dim' }, compareText(stack, rival))]
      : []),
    h(
      'p',
      { className: isTooHigh(item, world) ? 'bad' : 'dim' },
      isTooHigh(item, world)
        ? `${item.level}레벨부터 낄 수 있습니다. 지금 ${level}레벨입니다.`
        : `${item.level}레벨부터 · 팔면 ${goldText(item.sell_price)}`,
    ),
  );
}

function compareText(stack: ItemStack, rival: ItemStack): string {
  if (rival.item === stack.item && rival.plus === stack.plus) return '지금 낀 것과 같습니다.';
  const text = `${josa(titleOf(rival), '과', '와')} 비교한 숫자입니다.`;
  // 카드는 장비만 견준다. 무기마다 다른 배율은 바꿔 들어야 보인다.
  return itemOf(rival)?.weapon === itemOf(stack)?.weapon
    ? text
    : `${text} 무기 종류가 달라 바꿔 들면 체력과 공격력도 바뀝니다.`;
}

/** 레벨이 모자라 아직 못 끼는지. 환생한 사람에게는 그런 장비가 없다. */
export function isTooHigh({ level }: Item, { stats, boons }: World): boolean {
  return stats !== null && !canWear(rebirthsOf(boons), stats.level, level);
}

function lines(world: World, stack: ItemStack): StatLine[] {
  return statLines(world.inventory, stack, masteryOf(world));
}

function statRow({ label, value, diff, unit }: StatLine): HTMLElement[] {
  const change =
    diff === null || diff === 0
      ? []
      : [
          h(
            'span',
            { className: diff > 0 ? 'good' : 'bad' },
            `${diff > 0 ? '▲' : '▼'}${valueText(Math.abs(diff), unit)}`,
          ),
        ];
  return [h('dt', {}, label), h('dd', {}, valueText(value, unit), ...change)];
}

function valueText(value: number, unit: StatLine['unit']): string {
  return unit === '%' ? percentText(value) : String(value);
}

function typeText({ slot, weapon }: Item): string {
  if (weapon !== null) return weaponOf(weapon).name;
  return slot === 'armor' ? '갑옷' : '장신구';
}
