import type { Combat } from '../game/combat';
import {
  FOCUS,
  ITEMS,
  POTION_KEYS,
  SHOP,
  SKILL_KEYS,
  SWAP_COOLDOWN_MS,
  type Weapon,
  aimsAhead,
  armKey,
  isMove,
  isUltimate,
  kindOf,
  powerOf,
  skillsOf,
  weaponOf,
} from '../game/data';
import { NEXT_LIFE_TEXT, focusOf, focusState, kindsIn, lockText, strengthOf } from '../game/focus';
import { nextArm, rackOf } from '../game/gear';
import type { Stats, World } from '../game/world';
import { CooldownKey, Slot as GearSlot } from '../net/protocol';
import { type Sheet, itemIcon, skillIcon, uiIcon } from '../render/sheet';
import { h, setText } from './dom';
import { drawIcon } from './icon';
import { type CardText, SkillCard, costText, factsOf, lockSentence, powerOfSkill } from './skill-card';
import { Slot } from './slot';

/** 40픽셀 칸에 들어가게 줄인 말. 카드와 이름에는 다 적는다. */
const NEXT_LIFE_SHORT = '환생 뒤에';

export interface SkillBarActions {
  /** 공격 단추를 누르고 있는 동안. */
  holdAttack(held: boolean): void;
  /** `slot`은 스킬 칸의 순서(0~9). */
  skill(slot: number): void;
  swap(): void;
  /** 무기걸이의 `place`번째(0부터) 무기를 든다. */
  takeArm(place: number): void;
  /** 0은 체력 물약, 1은 마력 물약. */
  drink(kind: 0 | 1): void;
}

/** 칸 하나에 보여 줄 것. 매번 지금 상태로 다시 만든다. */
interface Described {
  card: CardText;
  /** 가리키는 동안 바닥에 두를 거리. */
  reach: number;
}

/** 아래 가운데의 무기, 스킬, 물약 칸. 자판과 똑같이 동작한다. */
export class SkillBar {
  readonly element: HTMLElement;
  private readonly attack: Slot;
  /** 다음에 들 무기. */
  private readonly next: Slot;
  private readonly skills: Slot[];
  private readonly potions: readonly [hp: Slot, mp: Slot];
  private readonly focusLine: HTMLElement;
  private readonly focusText = h('b');
  private readonly card = new SkillCard();
  private readonly described = new Map<HTMLElement, Described>();
  private pointed: HTMLElement | null = null;

  constructor(sheet: Sheet, actions: SkillBarActions) {
    this.attack = new Slot(sheet, 'Space', 'Space');
    this.next = new Slot(sheet, '', '');
    this.skills = SKILL_KEYS.map((key) => new Slot(sheet, key, key));
    this.potions = [new Slot(sheet, POTION_KEYS[0], POTION_KEYS[0]), new Slot(sheet, POTION_KEYS[1], POTION_KEYS[1])];
    holdable(this.attack.element, actions.holdAttack);
    this.next.element.onclick = () => actions.swap();
    this.skills.forEach(({ element }, i) => (element.onclick = () => actions.skill(i)));
    this.potions.forEach(({ element }, kind) => (element.onclick = () => actions.drink(kind as 0 | 1)));

    const group = (name: string, slots: readonly Slot[]) =>
      h('div', { className: `slots ${name}` }, ...slots.map(({ element }) => element));
    this.focusLine = h(
      'p',
      { className: 'focus-line' },
      h('span', {}, drawIcon(sheet, uiIcon('focus'), 1, 'pixel-icon'), this.focusText),
    );
    this.element = h(
      'section',
      { className: 'skill-bar', attrs: { 'aria-label': '무기, 스킬, 물약' } },
      this.focusLine,
      group('arms', [this.next, this.attack]),
      group('skills', this.skills),
      group('potions', this.potions),
      this.card.element,
    );
    // 단추를 누른 뒤에 Space가 그 단추를 또 누르지 않게 초점을 옮기지 않는다.
    this.element.addEventListener('mousedown', (event) => event.preventDefault());
    this.watchPointer();
  }

  /** 가리키고 있는 칸의 사거리. 없으면 0. */
  get reach(): number {
    return (this.pointed && this.described.get(this.pointed)?.reach) ?? 0;
  }

  update(world: World, combat: Combat, now: number): void {
    const { self, stats, focus, boons } = world;
    if (!self || !stats) return;
    const kind = kindOf(self.weapon);
    const weapon = weaponOf(kind);
    const goal = focusState(focus, stats.level, kind);
    const held = world.worn(GearSlot.Main);
    const heldItem = held && ITEMS.get(held.item);
    const farText = aimsAhead(weapon) ? ', 바라보는 쪽에 대상 없음' : ', 대상이 멀리 있음';
    const caster = {
      atk: stats.atk,
      focus: focusOf(focus, kind),
      weaponAtk: heldItem ? powerOf(heldItem, held.plus).atk : 0,
      boon: boons.powers[kind - 1] ?? 0,
    };
    this.showAttack(weapon, world, combat, now);
    this.showNext(world, now);
    skillsOf(kind).forEach((skill, i) => {
      const slot = this.skills[i]!;
      const lock = lockText(skill, focus, stats.level);
      const next = lock !== null && skill.unlock === `focus${goal?.slot}`;
      const sentence = lock && lockSentence(skill, lock, next ? goal!.text : null, focus);
      const cost = costText(skill);
      const poor = stats.mp < skill.mp;
      const blocked = combat.isBlocked(skill) ? ', 막혀 있음' : '';
      // 맞힐 것이 없어도 누르면 허공에 나가므로, 쓸 수 없는 칸처럼 흐리게 하지는 않는다.
      const misses = !poor && combat.isFar(skill, now);
      const why = poor ? ', 마력 부족' : misses ? farText : blocked;
      const { key, name, desc, mp } = skill;
      slot.show(
        {
          icon: skillIcon(key),
          label: sentence
            ? `${name}, ${desc}, 잠김, ${sentence.replace('\n', ', ')}`
            : `${name}, 마력 ${mp}${cost ? `, ${cost}` : ''}${why}`,
          corner: `${mp}`,
          lock: lock === NEXT_LIFE_TEXT ? NEXT_LIFE_SHORT : lock,
          state: lock ? 'locked' : poor ? 'poor' : misses ? 'miss' : why ? 'far' : null,
          // 전념을 세기 전에는 어떤 무기로 싸워도 되므로 눈에 띄게 하지 않는다.
          next: next && stats.level >= FOCUS.first_level,
          ultimate: lock === null && isUltimate(skill),
          cooldown: world.cooldowns.get(skill.id) ?? null,
          rest: lock ? null : combat.rest,
        },
        now,
      );
      this.described.set(slot.element, {
        card: {
          title: name,
          key: SKILL_KEYS[i]!,
          desc,
          power: lock ? [] : powerOfSkill(skill, caster),
          facts: factsOf(skill, boons.cooldowns[kind - 1] ?? 0),
          warning: cost,
          lock: sentence,
        },
        reach: isMove(skill) ? 0 : skill.range || skill.size,
      });
    });
    this.showPotions(stats, world, now);
    this.showFocus(goal, kindsIn(focus.band).includes(kind));
    const pointed = this.pointed && this.described.get(this.pointed);
    if (pointed) this.card.show(this.pointed!, pointed.card);
  }

  private showAttack(weapon: Weapon, { self, focus }: World, combat: Combat, now: number): void {
    const item = ITEMS.get(self!.weapon);
    const count = focusOf(focus, weapon.id);
    const facts = [`사거리 ${weapon.range}칸`];
    if (count > 0) {
      facts.push(`전념 ${count}, 스킬 ${strengthOf(count)}% 강해짐`);
    }
    this.attack.show(
      {
        icon: item ? itemIcon(item.key) : uiIcon('swap'),
        label: `${weapon.name} 기본 공격`,
        rest: combat.rest,
      },
      now,
    );
    this.described.set(this.attack.element, {
      card: {
        title: item?.name ?? weapon.name,
        key: 'Space',
        desc: `${weapon.desc}. 누르고 있으면 계속 공격합니다.`,
        facts: facts.join(' · '),
      },
      reach: weapon.range,
    });
  }

  private showNext(world: World, now: number): void {
    const stack = nextArm(world.inventory);
    const item = stack && ITEMS.get(stack.item);
    // 무기 칸이 둘뿐이면 다음 무기는 언제나 예비 무기다.
    const which = world.boons.slots > 0 ? '다음' : '예비';
    // 무기는 무기걸이의 자리마다 숫자 키가 있다. 이 칸에는 다음 무기의 것을 적는다.
    const place = stack ? rackOf(world.inventory).indexOf(stack) : -1;
    const key = armKey(place < 0 ? 1 : place);
    this.next.setKey(key);
    this.next.show(
      {
        icon: item ? itemIcon(item.key) : uiIcon('swap'),
        label: item ? `무기 바꾸기, ${which} ${item.name}` : '예비 무기 없음',
        state: item ? null : 'locked',
        cooldown: world.cooldowns.get(CooldownKey.Swap) ?? null,
      },
      now,
    );
    this.described.set(this.next.element, {
      card: {
        title: item?.name ?? '예비 무기 없음',
        key,
        desc: item
          ? `${weaponOf(kindOf(stack!.item)).desc}. 싸우는 중에도 바꿀 수 있습니다.`
          : '가방에서 예비 칸에 무기를 끼우면 싸우는 중에도 바꿔 들 수 있습니다.',
        facts: `재사용 ${SWAP_COOLDOWN_MS / 1000}초`,
      },
      reach: 0,
    });
  }

  private showPotions(stats: Stats, world: World, now: number): void {
    const { heal_ratio, cooldown_ms } = SHOP.potion;
    const kinds = [
      ['체력', 'hp_potion', stats.hp_potion, CooldownKey.HpPotion, POTION_KEYS[0]],
      ['마력', 'mp_potion', stats.mp_potion, CooldownKey.MpPotion, POTION_KEYS[1]],
    ] as const;
    kinds.forEach(([name, icon, count, cooldown, key], i) => {
      const slot = this.potions[i]!;
      slot.show(
        {
          icon: itemIcon(icon),
          label: `${name} 물약 ${count}개`,
          corner: `${count}`,
          state: count === 0 ? 'poor' : null,
          cooldown: world.cooldowns.get(cooldown) ?? null,
        },
        now,
      );
      this.described.set(slot.element, {
        card: {
          title: `${name} 물약`,
          key,
          desc: `${name}을 ${Math.round(heal_ratio * 100)}% 채웁니다. 상점에서 삽니다.`,
          facts: `${count}개 있음 · 재사용 ${cooldown_ms / 1000}초`,
        },
        reach: 0,
      });
    });
  }

  private showFocus(goal: ReturnType<typeof focusState>, going: boolean): void {
    this.focusLine.hidden = goal === null;
    if (!goal) return;
    setText(this.focusText, `전념 ${goal.slot}번: ${goal.text}`);
    this.focusLine.classList.toggle('going', going);
  }

  /** 손가락으로 누르는 것은 쓰는 것이므로 설명을 띄우지 않는다. */
  private watchPointer(): void {
    const point = (target: EventTarget | null) => {
      this.pointed = (target as Element | null)?.closest<HTMLElement>('.slot') ?? null;
      const described = this.pointed && this.described.get(this.pointed);
      if (described) this.card.show(this.pointed!, described.card);
      else this.card.hide();
    };
    const { element } = this;
    element.addEventListener('pointerover', (event) => {
      if (event.pointerType === 'mouse') point(event.target);
    });
    element.addEventListener('pointerleave', () => point(null));
    element.addEventListener('focusin', ({ target }) => {
      if ((target as Element).matches(':focus-visible')) point(target);
    });
    element.addEventListener('focusout', () => point(null));
  }
}

function holdable(button: HTMLButtonElement, hold: (held: boolean) => void): void {
  const release = () => hold(false);
  button.addEventListener('pointerdown', (event) => {
    if (event.button === 0) hold(true);
  });
  button.addEventListener('pointerup', release);
  button.addEventListener('pointerleave', release);
  button.addEventListener('pointercancel', release);
  // 자판으로 단추를 누르면 pointer 이벤트 없이 click만 온다.
  button.addEventListener('click', ({ detail }) => {
    if (detail !== 0) return;
    hold(true);
    release();
  });
}
