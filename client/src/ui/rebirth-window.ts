import { BOSS, REBIRTH, WEAPONS, kindOf } from '../game/data';
import { focusOf } from '../game/focus';
import {
  TOO_LOW_TEXT,
  bodyGainText,
  bodyPercent,
  canPick,
  gainText,
  mpGainText,
  mpPercent,
  needsWeapon,
  rebirthsOf,
  whyNotReborn,
} from '../game/rebirth';
import { HOME_TOWN, zoneAt } from '../game/zones';
import { RejectCode } from '../net/protocol';
import { h } from './dom';
import { type MenuContext, OFFLINE_TEXT } from './menu-context';
import { walkByArrows } from './menu-grid';
import { GameWindow } from './menu-window';
import { boonDetail, boonRows, weaponGrid } from './rebirth-choices';

const INTRO =
  '1레벨로 돌아가는 대신 하나를 골라 영영 지닙니다. 같은 것을 다시 골라도 쌓이고, 횟수에는 끝이 없습니다. ' +
  `무엇을 고르든 최대 체력과 방어력도 ${REBIRTH.body_percent}%씩 오르고, ` +
  `최대 마력은 ${REBIRTH.mp_percent}%씩 ${100 + REBIRTH.mp_max_percent}%가 될 때까지 오릅니다.`;
/** 앞 단추를 두 번 눌러도 새로 나온 단추가 눌리지 않게, 나온 뒤 이만큼은 듣지 않는다. */
const SETTLE_MS = 500;

/** 무엇을 얻을지 고르고, 한 번 더 확인하고 환생한다. */
export class RebirthWindow extends GameWindow {
  /** 고른 은혜. 아직이면 null. */
  private boon: number | null = null;
  /** 고른 무기의 종류. 처음에는 손에 든 것이다. */
  private kind = 1;
  /** 확인하는 화면이 나온 때. 고르는 중이면 null. */
  private askedAt: number | null = null;
  private drawn = '';
  /** 환생하겠다고 보내고 답을 기다리는 중. */
  private asked = false;

  constructor(
    private readonly context: MenuContext,
    private readonly isGuest: () => boolean,
    onClose: () => void,
  ) {
    super('rebirth', '환생', onClose);
  }

  /** 서버의 답을 기다리는 중인지. */
  get waiting(): boolean {
    return this.asked;
  }

  override open(): void {
    this.boon = null;
    this.kind = kindOf(this.context.world.self?.weapon ?? 0);
    this.askedAt = null;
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
    const text = this.reasonOf(code) ?? usual;
    this.say(text, 'bad');
    return text;
  }

  refresh(force = false): void {
    const { world } = this.context;
    const { stats, focus, boons, self, me } = world;
    if (!stats || !self) return;
    const isHome = zoneAt(me.x, me.y) === HOME_TOWN;
    const state = JSON.stringify([
      stats.level, focus.counts, boons, self.weapon, isHome, world.isFightingBoss, this.isGuest(),
    ]);
    if (!force && state === this.drawn) return;
    this.drawn = state;
    const why = whyNotReborn(stats);
    const count = rebirthsOf(boons);
    const head = [
      h('p', {}, INTRO),
      ...(count > 0 ? [h('p', { className: 'dim' }, `지금까지 환생 ${count}번, 최대 체력과 방어력 +${bodyPercent(count) - 100}%, 최대 마력 +${mpPercent(count) - 100}%`)] : []),
      ...(why ? [h('p', { className: 'bad', attrs: { role: 'status' } }, why)] : []),
    ];
    // 고른 것을 더 고를 수 없게 됐으면 확인할 것도 없다.
    if (this.askedAt !== null && this.canGo) this.render(...head, ...this.confirmation(why !== null));
    else this.render(...head, ...this.choices());
  }

  private get canGo(): boolean {
    return this.boon !== null && canPick(this.context.world.boons, this.boon, this.kind);
  }

  private choices(): HTMLElement[] {
    const { world, sheet } = this.context;
    const { boon, kind } = this;
    const { boons } = world;
    const rows = boonRows(boons, boon, (picked) => {
      this.boon = picked;
      if (needsWeapon(picked) && !canPick(boons, picked, this.kind)) {
        this.kind = WEAPONS.find(({ id }) => canPick(boons, picked, id))?.id ?? this.kind;
      }
      this.picked();
    });
    // 첫 칸이 끝에 닿아 잠기면 Tab으로 들어올 수 없다.
    walkByArrows(rows, '.boon:enabled');
    const next = h(
      'button',
      { className: 'button primary', type: 'button', disabled: !this.canGo, attrs: { 'data-key': 'next', 'data-next': '' } },
      boon === null ? '얻을 것을 고르세요' : '다음',
    );
    next.onclick = () => this.ask();
    const actions = h('div', { className: 'window-actions rebirth-actions' }, next);
    if (boon === null || !needsWeapon(boon)) return [rows, actions];
    const grid = weaponGrid(sheet, boons, boon, kind, (picked) => {
      this.kind = picked;
      this.picked();
    });
    walkByArrows(grid, '.boon-weapon:enabled');
    return [rows, grid, boonDetail(world, boon, kind), actions];
  }

  private redraw(): void {
    this.say('');
    this.refresh(true);
  }

  /** 낮은 화면에서도 고른 것이 무엇을 바꾸는지 바로 보인다. */
  private picked(): void {
    this.redraw();
    this.body.querySelector('.detail')?.scrollIntoView({ block: 'nearest' });
  }

  private ask(): void {
    this.askedAt = performance.now();
    this.redraw();
    this.body.scrollTop = 0;
    // 되돌릴 수 없는 단추에는 초점이 저절로 가지 않는다.
    this.body.querySelector<HTMLElement>('[data-key="stop"]')?.focus({ preventScroll: true });
  }

  private confirmation(blocked: boolean): HTMLElement[] {
    const { stats, boons, focus, isFightingBoss, me } = this.context.world;
    const focused = WEAPONS.map(({ id, name }) => ({ name, count: focusOf(focus, id) })).filter(
      ({ count }) => count > 0,
    );
    const part = (title: string, ...lines: (string | HTMLElement)[]) => [
      h('dt', {}, title),
      h('dd', {}, ...lines.map((line) => h('p', {}, line))),
    ];
    const list = h(
      'dl',
      { className: 'rebirth-parts' },
      ...part(
        '얻는 것',
        h('strong', {}, gainText(boons, this.boon!, this.kind)),
        bodyGainText(rebirthsOf(boons)),
        ...[mpGainText(rebirthsOf(boons))].filter((text) => text !== null),
      ),
      ...part(
        '사라지는 것',
        `레벨 ${stats!.level} → 1`,
        '10, 20, 30레벨 스킬은 그 레벨이 되면 다시 열립니다',
      ),
      ...(zoneAt(me.x, me.y) === HOME_TOWN ? [] : part('돌아가는 곳', HOME_TOWN.name)),
      ...part(
        '남는 것',
        '골드, 물약, 장비와 강화, 앞서 얻은 은혜',
        '끼고 있는 장비는 1레벨이 되어도 그대로 낍니다',
        ...(focused.length > 0
          ? [
              `전념: ${focused.map(({ name, count }) => `${name} ${count}번`).join(', ')}`,
              '전념으로 연 스킬은 1레벨부터 쓸 수 있습니다',
            ]
          : []),
      ),
    );
    const button = (key: string, text: string, className: string, run: () => void) => {
      const element = h(
        'button',
        {
          className: `button ${className}`,
          type: 'button',
          // `disabled`로 두면 자판으로 누르던 초점을 잃는다.
          attrs: { 'data-key': key, ...(this.asked ? { 'aria-disabled': 'true', 'data-locked': '' } : {}) },
        },
        text,
      );
      element.onclick = () => {
        const settled = performance.now() - this.askedAt! >= SETTLE_MS;
        if (settled && !this.asked) run();
      };
      return element;
    };
    const go = button('go', '환생하기', 'danger', () => this.go());
    go.disabled = blocked;
    const stop = button('stop', '그만두기', 'plain', () => {
      this.askedAt = null;
      this.redraw();
    });
    return [
      list,
      ...(isFightingBoss
        ? [h('p', { className: 'bad' }, `지금 환생하면 ${BOSS.name} 보상을 1레벨 몫으로 받습니다.`)]
        : []),
      ...(this.isGuest()
        ? [h('p', { className: 'dim' }, '게스트입니다. 가입하면 다른 기기에서도 이어 할 수 있습니다.')]
        : []),
      h('p', { className: 'bad' }, '되돌릴 수 없습니다.'),
      h('div', { className: 'window-actions rebirth-actions' }, stop, go),
    ];
  }

  private go(): void {
    const { boon, kind } = this;
    if (boon === null) return;
    const weapon = needsWeapon(boon) ? kind : 0;
    if (!this.context.send({ type: 'Rebirth', boon, weapon })) {
      this.say(OFFLINE_TEXT, 'bad');
      return;
    }
    this.asked = true;
    this.redraw();
  }

  /** 다른 곳에서와 뜻이 다른 거절. */
  private reasonOf(code: number): string | null {
    return code === RejectCode.LevelTooLow ? TOO_LOW_TEXT : null;
  }
}
