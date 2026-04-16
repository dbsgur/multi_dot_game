import { starterGear } from '../game/worn';
import { RejectCode } from '../net/protocol';
import { h } from './dom';
import { LookPicker } from './look-picker';
import { type MenuContext, OFFLINE_TEXT } from './menu-context';
import { GameWindow } from './menu-window';

const INTRO = '무엇을 끼든 고른 겉모습은 그대로입니다. 언제 어디서나 값 없이 바꿉니다.';
const TOO_SOON = '방금 바꿨습니다. 잠시 뒤에 다시 눌러 주세요.';
const UNKNOWN = '고를 수 없는 겉모습입니다. 새로고침한 뒤 다시 해 보세요.';
const FALLEN = '쓰러져 있어 바꿀 수 없습니다';
const NO_ANSWER = '바꾸지 못했습니다. 다시 눌러 주세요.';
/** 서버는 쓰러진 사람의 부탁에 답하지 않는다. 보낸 뒤에 쓰러졌을 때 마냥 기다리지 않는다. */
const ANSWER_MS = 3000;

/** 겉모습. 인종, 성별, 머리, 옷을 다시 고른다. */
export class LookWindow extends GameWindow {
  private readonly picker: LookPicker;
  private readonly apply = h(
    'button',
    { className: 'button primary', type: 'button', attrs: { 'data-key': 'apply' } },
    '바꾸기',
  );
  /** 서버에 보내고 답을 기다리는 모습. */
  private asked: number | null = null;
  private askedAt = 0;
  private drawn = '';
  private shownGear = '';

  constructor(
    private readonly context: MenuContext,
    onClose: () => void,
  ) {
    super('look', '겉모습', onClose);
    const { world } = context;
    this.picker = new LookPicker(
      world.self?.look ?? 0,
      () => world.self ?? starterGear(1),
      () => {
        this.say('');
        this.refresh(true);
      },
    );
    this.apply.onclick = () => this.ask();
    this.body.append(
      h('p', {}, INTRO),
      this.picker.element,
      h('div', { className: 'window-actions' }, this.apply),
    );
  }

  /** 서버의 답을 기다리는 중인지. */
  get waiting(): boolean {
    return this.asked !== null;
  }

  override open(): void {
    const { self } = this.context.world;
    if (self) this.picker.value = self.look;
    super.open();
  }

  /** 서버가 내 모습을 바꿨다고 알렸다. */
  changed(): void {
    const mine = this.asked !== null;
    this.asked = null;
    if (!this.isOpen) return;
    if (mine) this.say('겉모습을 바꿨습니다.', 'good');
    this.refresh(true);
  }

  /** 기다리던 답이 이제 오지 않는다. */
  answered(): void {
    if (this.asked === null) return;
    this.asked = null;
    if (this.isOpen) this.refresh(true);
  }

  /** 서버가 거절했다. 창에 적을 이유를 돌려준다. `usual`은 다른 곳에서 쓰는 말이다. */
  rejected(code: number, usual: string): string {
    this.answered();
    const text = code === RejectCode.Cooldown ? TOO_SOON : code === RejectCode.NotFound ? UNKNOWN : usual;
    this.say(text, 'bad');
    return text;
  }

  refresh(force = false): void {
    const { self } = this.context.world;
    if (!self) return;
    if (this.asked !== null && performance.now() - this.askedAt > ANSWER_MS) {
      this.asked = null;
      this.say(NO_ANSWER, 'bad');
    }
    const gear = `${self.weapon}/${self.armor}/${self.accessory}`;
    const state = `${self.look}/${gear}/${this.picker.value}/${this.asked}/${self.dead}`;
    if (!force && state === this.drawn) return;
    this.drawn = state;
    // 낀 것이 바뀌었으면 미리 보기도 그것을 낀다.
    if (gear !== this.shownGear) {
      this.shownGear = gear;
      this.picker.refresh();
    }
    const same = this.picker.value === self.look;
    this.apply.disabled = same || this.waiting || self.dead;
    this.apply.textContent = this.waiting
      ? '바꾸는 중'
      : same
        ? '지금 겉모습입니다'
        : self.dead
          ? FALLEN
          : '바꾸기';
  }

  private ask(): void {
    const look = this.picker.value;
    if (!this.context.send({ type: 'Look', look })) {
      this.say(OFFLINE_TEXT, 'bad');
      return;
    }
    this.asked = look;
    this.askedAt = performance.now();
    this.say('');
    this.refresh(true);
  }
}
