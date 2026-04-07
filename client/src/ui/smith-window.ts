import { armsOf, bagOf, itemOf, masteryOf, titleOf, upgradeOf } from '../game/gear';
import { nextGlowText } from '../game/gear-glow';
import { goldText, whyShort } from '../game/trade';
import type { ItemStack, Stats } from '../game/world';
import { type ServerMsgOf, Slot } from '../net/protocol';
import { itemIcon } from '../render/sheet';
import { gearCard, gearSlot, gradeClass } from './bag-card';
import { h } from './dom';
import { drawIcon } from './icon';
import { type MenuContext, OFFLINE_TEXT } from './menu-context';
import { walkByArrows } from './menu-grid';
import { GameWindow } from './menu-window';
import { purseLine } from './shop-purse';

/** 답이 바로 와도 망치질이 끝날 때까지는 결과를 감춘다. */
const HAMMER_MS = 750;
/** 답이 이만큼 오지 않으면 사라진 것으로 본다. */
const ANSWER_MS = 4000;
const SPARKS = 8;

type Enhanced = ServerMsgOf<'Enhanced'>;

/** 대장간. 누르기 전에 성공했을 때의 숫자와 확률, 비용을 보여 준다. */
export class SmithWindow extends GameWindow {
  private picked: number | null = null;
  private drawn = '';
  /** 두드리는 중. 그동안 온 새 상태는 결과를 보여 줄 때 함께 그린다. */
  private strike: { until: number; timer: ReturnType<typeof setTimeout> } | null = null;

  constructor(
    private readonly context: MenuContext,
    onClose: () => void,
  ) {
    super('smith', '대장간', onClose);
    context.tooltip.attach(this.body, ({ dataset }) => {
      const uid = Number(dataset['uid']);
      const stack = this.candidates().find((one) => one.uid === uid);
      return stack && uid !== this.picked ? gearCard(context.sheet, context.world, stack) : null;
    });
  }

  override open(): void {
    this.stopStrike();
    this.picked = this.context.world.worn(Slot.Main)?.uid ?? null;
    super.open();
  }

  override close(): void {
    this.stopStrike();
    super.close();
  }

  refresh(force = false): void {
    const { inventory, stats, focus, boons } = this.context.world;
    if (!stats || (this.strike && !force)) return;
    const state = JSON.stringify([inventory, stats.level, stats.gold, focus.counts, boons]);
    if (!force && state === this.drawn) return;
    this.drawn = state;
    this.context.tooltip.hide();
    const grid = h(
      'div',
      { className: 'gear-grid', attrs: { role: 'group', 'aria-label': '강화할 장비' } },
      ...this.candidates().map((stack) => {
        const button = gearSlot(this.context.sheet, this.context.world, stack, {
          selected: stack.uid === this.picked,
          showWorn: true,
        });
        button.disabled = this.strike !== null;
        button.onclick = () => this.pick(stack.uid);
        return button;
      }),
    );
    this.render(
      h('div', { className: 'tabs' }, h('span', {}, '강화할 장비'), purseLine(this.context.sheet, stats)),
      grid,
      this.forge(stats),
    );
    walkByArrows(grid, '.gear');
  }

  /** 강화의 답. 망치질이 끝나는 때에 맞춰 보여 준다. */
  enhanced(msg: Enhanced): void {
    const { strike } = this;
    if (!strike) return;
    clearTimeout(strike.timer);
    strike.timer = setTimeout(() => this.reveal(msg), Math.max(0, strike.until - performance.now()));
  }

  rejected(): void {
    this.stopStrike();
    this.refresh(true);
  }

  /** 낀 것이 먼저, 그다음 가방 순서. */
  private candidates(): ItemStack[] {
    const { world } = this.context;
    const worn = [world.worn(Slot.Armor), world.worn(Slot.Accessory)].filter((stack) => stack !== undefined);
    const { inventory } = world;
    return [...armsOf(inventory), ...worn, ...bagOf(inventory)].filter((stack) => itemOf(stack));
  }

  private pick(uid: number): void {
    this.picked = uid;
    this.say('');
    this.refresh(true);
  }

  private forge(stats: Stats): HTMLElement {
    const stack = this.candidates().find(({ uid }) => uid === this.picked);
    if (!stack) return h('div', { className: 'detail dim' }, '강화할 장비를 고르세요.');
    const item = itemOf(stack)!;
    const upgrade = upgradeOf(stack, masteryOf(this.context.world));
    const icon = h(
      'div',
      { className: 'anvil' },
      drawIcon(this.context.sheet, itemIcon(item.key), 3, 'gear-icon'),
      ...Array.from({ length: SPARKS }, (_, i) => {
        const spark = h('i');
        spark.style.setProperty('--turn', `${(360 / SPARKS) * i}deg`);
        return spark;
      }),
    );
    if (!upgrade) {
      return h(
        'div',
        { className: 'detail forge' },
        icon,
        h('strong', { className: gradeClass(item) }, titleOf(stack)),
        h('p', { className: 'dim' }, '더 강화할 수 없습니다. 끝까지 해냈습니다.'),
      );
    }
    const { cost, chance, changes } = upgrade;
    const why = whyShort(cost, stats);
    const working = this.strike !== null;
    const glowText = nextGlowText(stack.plus);
    const button = h(
      'button',
      {
        className: 'button primary',
        type: 'button',
        // 두드리는 동안에도 초점을 잃지 않아야 Enter로 이어서 할 수 있다.
        disabled: why !== null,
        attrs: {
          'data-key': 'enhance',
          'aria-disabled': String(working || why !== null),
          ...this.context.lock.attrs,
        },
      },
      working ? '두드리는 중' : `${goldText(cost)}로 강화하기`,
    );
    button.onclick = () => this.enhance(stack);
    return h(
      'div',
      { className: `detail forge${working ? ' working' : ''}` },
      icon,
      h(
        'strong',
        { className: gradeClass(item) },
        `${titleOf(stack)} → +${stack.plus + 1}`,
      ),
      h(
        'dl',
        { className: 'stats' },
        ...changes.flatMap(({ label, from, to }) => [
          h('dt', {}, label),
          h('dd', {}, from === to ? from : `${from} → `, ...(from === to ? [] : [h('span', { className: 'good' }, to)])),
        ]),
        h('dt', {}, '성공'),
        h('dd', { className: chance < 0.5 ? 'bad' : '' }, chanceText(chance)),
      ),
      h('p', { className: 'dim' }, chance < 1 ? '실패하면 골드만 잃고 장비는 그대로입니다.' : '꼭 성공합니다.'),
      ...(glowText ? [h('p', { className: 'dim' }, glowText)] : []),
      ...(why ? [h('p', { className: 'bad', attrs: { role: 'status' } }, why)] : []),
      h('div', { className: 'window-actions' }, button),
    );
  }

  private enhance({ uid }: ItemStack): void {
    if (this.strike || this.context.lock.locked) return;
    if (!this.context.send({ type: 'Enhance', uid })) {
      this.say(OFFLINE_TEXT, 'bad');
      return;
    }
    this.say('');
    const timer = setTimeout(() => this.rejected(), ANSWER_MS);
    this.strike = { until: performance.now() + HAMMER_MS, timer };
    this.refresh(true);
  }

  private reveal({ uid, ok, plus }: Enhanced): void {
    this.stopStrike();
    this.refresh(true);
    if (this.picked === uid) {
      this.body.querySelector('.forge')?.classList.add(ok ? 'succeeded' : 'failed');
    }
    if (ok) this.say(`강화에 성공했습니다. +${plus}`, 'good');
    else this.say('강화에 실패했습니다. 장비는 그대로입니다.', 'bad');
  }

  private stopStrike(): void {
    clearTimeout(this.strike?.timer);
    this.strike = null;
  }
}

function chanceText(chance: number): string {
  return `${Math.round(chance * 100)}%`;
}
