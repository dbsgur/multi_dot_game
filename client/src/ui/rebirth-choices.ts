import {
  ITEMS,
  REBIRTH,
  SKILL_REST_MS,
  type Skill,
  WEAPONS,
  isUltimate,
  isUnlocked,
  skillsOf,
  weaponOf,
} from '../game/data';
import { focusOf } from '../game/focus';
import { masteryOf, percentText, supportOf } from '../game/gear';
import {
  type Boons,
  canPick,
  cooldownOf,
  gainText,
  mostFocused,
  openSlots,
  startingWeapon,
  stepMsOf,
  withBoon,
} from '../game/rebirth';
import type { World } from '../game/world';
import { Boon, Slot } from '../net/protocol';
import { type Sheet, itemIcon } from '../render/sheet';
import { h } from './dom';
import { drawIcon } from './icon';

interface Row {
  boon: number;
  name: string;
  text(boons: Boons): string;
  /** 끝까지 골라 더 고를 수 없을 때의 말. */
  end: string;
}

const ROWS: readonly Row[] = [
  {
    boon: Boon.Slot,
    name: '무기 칸',
    text: (boons) => {
      const [slots, kinds] = [openSlots(boons).length, mostFocused(boons)];
      return (
        `무기 칸 ${slots}개 → ${slots + 1}개. ` +
        `함께 전념할 수 있는 무기도 ${kinds}종류 → ${kinds + 1}종류로 늘어납니다.`
      );
    },
    end: `${2 + REBIRTH.max_slots}칸을 모두 열었습니다.`,
  },
  {
    boon: Boon.Cooldown,
    name: '스킬 재사용',
    text: () =>
      `고른 무기류의 스킬을 ${REBIRTH.cooldown_step_ms / 1000}초 빨리 다시 씁니다. 0초가 될 때까지 줄어들고, ` +
      `스킬을 쓴 뒤 ${SKILL_REST_MS / 1000}초 쉬는 것은 그대로입니다.`,
    // 끝은 무기류마다 다르다.
    end: '',
  },
  {
    boon: Boon.Power,
    name: '공격력',
    text: () =>
      `고른 무기류의 공격력이 ${REBIRTH.atk_percent}% 오릅니다. 끝이 없습니다. 보스의 체력도 그만큼 늘어납니다.`,
    end: '',
  },
  {
    boon: Boon.Speed,
    name: '이동 속도',
    text: (boons) => {
      const step = (of: Boons) => `${(stepMsOf(of) / 1000).toFixed(2)}초`;
      const left = REBIRTH.step_ms.length - 1 - boons.speed;
      const after = withBoon(boons, Boon.Speed, 0);
      return `한 칸 ${step(boons)} → ${step(after)}. 앞으로 ${left}번 고를 수 있습니다.`;
    },
    end: '더 빨라질 수 없습니다.',
  },
];

/** 은혜 넷. `picked`는 고른 것. */
export function boonRows(boons: Boons, picked: number | null, pick: (boon: number) => void): HTMLElement {
  return h(
    'div',
    { className: 'boons', attrs: { role: 'group', 'aria-label': '무엇을 얻을지' } },
    ...ROWS.map(({ boon, name, text, end }) => {
      const over = end !== '' && !canPick(boons, boon, 0);
      const button = h(
        'button',
        {
          className: 'boon',
          type: 'button',
          disabled: over,
          attrs: { 'data-key': `boon-${boon}`, 'aria-pressed': String(boon === picked) },
        },
        h('strong', {}, name),
        h('span', {}, over ? end : text(boons)),
      );
      button.onclick = () => pick(boon);
      return button;
    }),
  );
}

/** 무기 아홉. 칸마다 지금까지 `boon`을 고른 횟수를 적는다. */
export function weaponGrid(
  sheet: Sheet,
  boons: Boons,
  boon: number,
  picked: number,
  pick: (kind: number) => void,
): HTMLElement {
  const counts = boon === Boon.Cooldown ? boons.cooldowns : boons.powers;
  return h(
    'div',
    { className: 'boon-weapons', attrs: { role: 'group', 'aria-label': '어느 무기류에' } },
    ...WEAPONS.map(({ id, name }) => {
      const button = h(
        'button',
        {
          className: 'boon-weapon',
          type: 'button',
          disabled: !canPick(boons, boon, id),
          attrs: { 'data-key': `kind-${id}`, 'aria-pressed': String(id === picked) },
        },
        drawIcon(sheet, itemIcon(startingWeapon(id).key), 2, 'gear-icon'),
        h('span', {}, name),
        h('span', { className: 'dim' }, `${counts[id - 1] ?? 0}번`),
      );
      button.onclick = () => pick(id);
      return button;
    }),
  );
}

/** 고른 무기류가 이번에 얼마나 좋아지는지. */
export function boonDetail(world: World, boon: number, kind: number): HTMLElement {
  const { boons } = world;
  const lines = boon === Boon.Cooldown ? cooldownLines(world, kind) : [powerLine(world, kind)];
  const over = WEAPONS.filter(({ id }) => !canPick(boons, boon, id)).map(({ name }) => name);
  return h(
    'div',
    { className: 'detail', attrs: { role: 'group', 'aria-label': `${weaponOf(kind).name}의 변화` } },
    ...lines,
    ...(over.length > 0 ? [h('p', { className: 'dim' }, `${over.join(', ')}: 더 줄일 스킬이 없습니다.`)] : []),
  );
}

function powerLine(world: World, kind: number): HTMLElement {
  const { boons } = world;
  const text = [gainText(boons, Boon.Power, kind)];
  const held = world.worn(Slot.Main);
  const item = held && ITEMS.get(held.item);
  if (item?.weapon === kind) {
    const after = withBoon(boons, Boon.Power, kind);
    const [now, next] = [boons, after].map((of) => supportOf(item, held!.plus, masteryOf({ focus: world.focus, boons: of })));
    if (now && next) text.push(`${now.name} ${percentText(now.percent)} → ${percentText(next.percent)}`);
  }
  return h('div', {}, ...text.map((line) => h('p', { className: 'good' }, line)));
}

function cooldownLines({ boons, focus, stats }: World, kind: number): HTMLElement[] {
  const count = boons.cooldowns[kind - 1] ?? 0;
  const skills = skillsOf(kind).map((skill) => ({
    name: nameOf(skill, stats!.level, focusOf(focus, kind)),
    now: cooldownOf(skill, count) / 1000,
    next: cooldownOf(skill, count + 1) / 1000,
  }));
  const shorter = skills.filter(({ now, next }) => next < now);
  return [
    h('p', { className: 'good' }, `이번에 줄어드는 스킬 ${shorter.length}개`),
    h(
      'ul',
      { className: 'boon-skills' },
      ...skills.map(({ name, now, next }) =>
        next < now
          ? h('li', {}, `${name} ${now}초 → ${next}초`)
          : h('li', { className: 'dim' }, `${name} ${now}초, 더 줄지 않음`),
      ),
    ),
    h('p', { className: 'dim' }, '스킬을 자주 쓰는 만큼 마력도 더 듭니다.'),
  ];
}

/** 필살기는 열기 전에 고르는 일이 많아 아직 쓸 수 없음을 함께 적는다. */
function nameOf(skill: Skill, level: number, focus: number): string {
  const closed = isUltimate(skill) && !isUnlocked(skill, level, focus);
  return closed ? `${skill.name} (아직 안 열림)` : skill.name;
}
