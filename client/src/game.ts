import { Account } from './account';
import { Combat, type Order, Refusal } from './game/combat';
import { kindOf, skillsOf, weaponOf } from './game/data';
import { type FocusNews, FocusWatch } from './game/focus-watch';
import { nextArm, rackOf } from './game/gear';
import { HeldAttack, HeldKeys } from './game/held-keys';
import type { WorldMap } from './game/map';
import { bossPrize, raresIn } from './game/prize';
import { openSlots } from './game/rebirth';
import { firstVisited } from './game/travel';
import { type Character, World } from './game/world';
import { WEBSOCKET_URL, fetchInfo } from './net/api';
import { Connection, type ConnectionState } from './net/connection';
import { Channel, RejectCode, type ServerFrame, type ServerMsgOf, Slot } from './net/protocol';
import type { Dial } from './net/transport';
import { REJECT_TEXT } from './reject-text';
import type { Scene } from './render/scene';
import type { Sheet } from './render/sheet';
import type { SavedCharacter } from './saved-character';
import { COME_BACK_TEXT } from './ui/boss-panel';
import { ConnectionOverlay } from './ui/connection-overlay';
import { Hud } from './ui/hud';
import { paintMap } from './ui/map-drawing';
import { Menu, WITHDRAWN_TEXT } from './ui/menu';
import type { CameBack } from './ui/title-first';

const HUD_EVERY_MS = 200;
const ONLINE_EVERY_MS = 30_000;

const SHOWN_AT_ONCE: ReadonlySet<string> = new Set(['Stats', 'Cooldown', 'Weapon']);

/** 누르고 있는데도 싸우지 않는 까닭. */
const STOPPED_TEXT = '공격을 멈췄습니다. `Space`를 다시 누르면 싸웁니다';

const VISITED_TEXT = '이제 지도(`M`)에서 여기로 바로 올 수 있습니다.';

const EMPTY_ARM_TEXT = '빈 칸입니다. 가방에서 무기를 끼워 주세요.';

/** 닿지 않아 쓰지 못했을 때 사거리를 보여 주는 시간. */
const REACH_MS = 1200;

/** `Digit1`이나 `Numpad1`부터 아홉까지. 스킬 칸의 순서와 같다. */
const SKILL_CODE = /^(?:Digit|Numpad)([1-9])$/;
/** 이동 스킬의 키. 숫자 키의 칸들 바로 뒤의 칸이다. */
const MOVE_CODE = 'KeyZ';
const MOVE_SLOT = 9;
const TOO_FAR: ReadonlySet<number> = new Set([
  Refusal.NoTarget, Refusal.TargetFar, Refusal.AllyFar, Refusal.OutOfRange,
]);

/** 운영자의 공지에 서버가 적는 이름. 보스 소식에는 이름이 없다. */
const OPERATOR = '공지';

interface GameOptions {
  root: HTMLElement;
  map: WorldMap;
  sheet: Sheet;
  scene: Scene;
  dial: Dial;
  character: SavedCharacter;
}

/** 접속부터 나갈 때까지. 입력, 통신, 상태, 화면을 잇는다. */
export class Game {
  readonly world: World;
  readonly combat: Combat;
  readonly connection: Connection;
  /** 처음 화면으로 돌아갈 때 끝난다. */
  readonly finished: Promise<CameBack>;

  private readonly keys = new HeldKeys();
  private readonly attackKey = new HeldAttack();
  /** 누르고 있는 동안 같은 이유를 되풀이해 알리지 않게 기억한다. */
  private saidRefusal: number | null = null;
  private readonly focusWatch = new FocusWatch();
  private missed = { reach: 0, until: 0 };
  private readonly hud: Hud;
  private readonly overlay: ConnectionOverlay;
  private readonly scene: Scene;
  private readonly account: Account;
  private readonly menu: Menu;
  private readonly listeners = new AbortController();
  private readonly onlineTimer: ReturnType<typeof setInterval>;
  private hudUpdatedAt = 0;
  private leave!: (notice: string | null, loginAs?: string | null) => void;

  constructor({ root, map, sheet, scene, dial, character }: GameOptions) {
    this.scene = scene;
    this.world = new World(map);
    this.combat = new Combat(this.world);
    this.finished = new Promise((resolve) => {
      this.leave = (notice, loginAs = null) => {
        this.destroy();
        resolve({ notice, loginAs });
      };
    });
    this.account = new Account(character);
    const picture = paintMap(map);
    this.menu = new Menu({
      sheet,
      map,
      picture,
      world: this.world,
      account: this.account,
      send: (msg) => this.connection.send(msg),
      notify: (text) => this.hud.notice.show(text, performance.now()),
      arrived: () => this.hud.arrived(),
      leave: (notice, loginAs) => this.leave(notice, loginAs),
    });
    this.hud = new Hud({
      root,
      map,
      picture,
      sheet,
      chat: {
        send: (text) => this.sendChat(text),
        openName: (name, anchor, byKeyboard) => this.menu.openName(name, anchor, byKeyboard),
      },
      menu: this.menu,
      actions: {
        holdAttack: (held) => (held ? this.pressAttack('button') : this.attackKey.release('button')),
        skill: (slot) => this.useSkill(slot),
        swap: () => this.swap(),
        takeArm: (place) => this.takeArm(place),
        drink: (kind) => this.drink(kind),
      },
    });
    this.overlay = new ConnectionOverlay(root, {
      reconnect: () => this.connection.start(),
      leave: () => this.leave(null),
    });
    this.connection = new Connection({
      token: () => this.account.freshToken(),
      mapHash: map.hash,
      webSocketUrl: WEBSOCKET_URL,
      loadInfo: fetchInfo,
      dial,
      onFrame: (frame) => this.receive(frame),
      onState: (state) => this.connectionChanged(state),
    });
    this.listen();
    this.onlineTimer = setInterval(() => void this.refreshOnline(), ONLINE_EVERY_MS);
    this.connection.start();
  }

  /** `character`를 그린 사람 그림의 열쇠(`겉모습/무기/갑옷/장신구`). 아직 화면에 없으면 null. */
  figureOf(character: Character): string | null {
    return this.scene.figureOf(character);
  }

  /** 그려 둔 사람 그림의 수. */
  get figureCount(): number {
    return this.scene.figureCount;
  }

  frame(now: number): void {
    const { world, combat } = this;
    world.effects.view = this.scene.view;
    if (this.connection.kind) {
      this.walk(now);
      this.castQueued(now);
      this.attack(now);
    }
    if (world.self) {
      const { target, ally } = combat;
      const reach = now < this.missed.until ? this.missed.reach : this.hud.reach;
      this.scene.draw(world.me.pose(now), world, { target, ally, reach }, now);
    }
    if (now - this.hudUpdatedAt >= HUD_EVERY_MS) {
      this.hudUpdatedAt = now;
      this.hud.update(world, combat, this.connection.rtt, now);
      this.menu.update(now);
    }
  }

  private walk(now: number): void {
    const dir = this.keys.dir(now);
    if (dir === null || this.world.self?.dead) return;
    const step = this.world.me.step(dir, now);
    if (!step) return;
    this.keys.consumeTap();
    this.connection.send({ type: 'Step', ...step });
  }

  private attack(now: number): void {
    if (!this.attackKey.wants(now)) return;
    const order = this.combat.attack(now);
    if (!order) return;
    this.attackKey.consumeTap();
    // 한 마리를 잡고도 계속 누르고 있을 때 둘레에 없다고 알리지는 않는다.
    if (order.type !== 'Refused') this.saidRefusal = Refusal.NoTarget;
    else if (order.reason === this.saidRefusal) return;
    else this.saidRefusal = order.reason;
    this.carryOut(order, now, weaponOf(this.heldKind).range);
  }

  private pressAttack(source: string): void {
    if (this.attackKey.press(source, performance.now())) this.saidRefusal = null;
  }

  private useSkill(slot: number): void {
    if (!this.connection.kind) return;
    const now = performance.now();
    const order = this.combat.skill(slot, now);
    if (order) this.carryOut(order, now, skillsOf(this.heldKind)[slot]!.range);
  }

  /** 조금 일찍 누른 스킬은 쓸 수 있게 된 때에, 무기를 바꾸는 동안 누른 스킬은 새 무기를 든 때에 나간다. */
  private castQueued(now: number): void {
    const slot = this.combat.pressedSlot;
    const order = this.combat.flush(now);
    if (order) this.carryOut(order, now, slot === null ? 0 : skillsOf(this.heldKind)[slot]!.range);
  }

  /** `slot` 칸의 무기를 손에 든다. 고르지 않으면 다음 무기다. */
  private swap(slot: number = nextArm(this.world.inventory)?.slot ?? Slot.Spare): void {
    if (!this.connection.kind) return;
    const now = performance.now();
    const order = this.combat.swap(slot, now);
    if (!order) return;
    if (order.type === 'Swap') this.tellFocus(this.focusWatch.beforeSwap(this.world, slot), now);
    this.carryOut(order, now);
  }

  /** 무기걸이의 `place`번째(0부터) 무기를 든다. 이미 들고 있거나 열리지 않은 자리면 아무 일도 없다. */
  private takeArm(place: number): void {
    const { inventory, boons } = this.world;
    const arm = rackOf(inventory)[place];
    if (arm && arm.slot !== Slot.Main) this.swap(arm.slot);
    else if (!arm && place < openSlots(boons).length) this.hud.notice.show(EMPTY_ARM_TEXT, performance.now());
  }

  private drink(kind: 0 | 1): void {
    if (!this.connection.kind) return;
    const now = performance.now();
    const order = this.combat.drink(kind, now);
    if (order) this.carryOut(order, now);
  }

  /** `reach`는 닿지 않았을 때 보여 줄 사거리. */
  private carryOut(order: Order, now: number, reach = 0): void {
    if (order.type === 'Refused') {
      this.hud.notice.show(REJECT_TEXT[order.reason]!, now);
      if (TOO_FAR.has(order.reason)) this.missed = { reach, until: now + REACH_MS };
      return;
    }
    this.connection.send(order);
    // 쉬는 시간을 다음 갱신까지 기다리지 않고 바로 보여 준다.
    this.hudUpdatedAt = -Infinity;
  }

  /** 전념이 정해지거나 끝날 수 있는 순간이면 누르던 공격을 멈추고 알린다. 새로 눌러야 다시 싸운다. */
  private tellFocus(news: FocusNews | null, now: number): void {
    if (!news) return;
    if (news.type === 'clear') {
      this.hud.advise(null, now);
      return;
    }
    const stopped = news.type === 'start' && this.attackKey.isHeld;
    if (news.type !== 'broken') {
      this.attackKey.clear();
      this.combat.halt();
    }
    this.hud.advise(stopped ? `${news.text}. ${STOPPED_TEXT}` : news.text, now);
  }

  private get heldKind(): number {
    return kindOf(this.world.self?.weapon ?? 0);
  }

  private receive(frame: ServerFrame): void {
    const now = performance.now();
    const { self, stats, focus, boss, boons, visited, isFightingBoss } = this.world;
    this.world.apply(frame, now);
    for (const msg of frame.msgs) {
      this.combat.apply(msg, now);
      this.menu.receive(msg, now);
      if (msg.type === 'Chat') this.showChat(msg);
      else if (msg.type === 'Reject') this.showReject(msg.code, now);
      else if (msg.type === 'Blocked') this.hud.chat.drop(msg.names);
      // 맞거나 스킬을 쓴 것은 다음 갱신까지 기다리지 않고 바로 보여 준다.
      else if (SHOWN_AT_ONCE.has(msg.type)) this.hudUpdatedAt = -Infinity;
    }
    this.tellFocus(this.focusWatch.update(this.world), now);
    // 다시 접속한 것이 아니라 이 프레임에서 바뀐 것만 알린다.
    if (!self || self !== this.world.self) return;
    const bossGone = isFightingBoss && this.world.boss?.id === 0;
    const prize = bossGone && stats ? bossPrize(frame.msgs, stats.level) : null;
    if (prize !== null) this.hud.bossFell(prize);
    if (stats && this.world.stats!.level > stats.level) {
      this.hud.levelUp(this.world, { level: stats.level, focus });
    }
    if (frame.msgs.some((msg) => msg.type === 'Reborn' && msg.id === self.id)) {
      this.attackKey.clear();
      this.combat.halt();
      this.hud.reborn(this.world, boons);
    }
    for (const { name } of raresIn(frame.msgs)) {
      this.hud.rareFound(name);
      this.world.effects.add('levelup', now, { owner: self });
    }
    if (boss?.id === 0 && this.world.boss!.id !== 0) this.hud.bossAppeared(this.world);
    if (firstVisited(visited, this.world.visited)) this.hud.advise(VISITED_TEXT, now);
    const died = frame.msgs.some((msg) => msg.type === 'Death' && msg.id === self.id);
    // 쓰러졌다는 칸은 3초면 사라지므로, 깨어난 뒤에도 남는 줄에 알린다.
    if (died && this.world.isFightingBoss) this.hud.advise(COME_BACK_TEXT, now);
  }

  private showReject(code: number, now: number): void {
    const text = REJECT_TEXT[this.combat.reasonOf(code)] ?? '요청이 거절되었습니다.';
    if (code === RejectCode.ChatLimit || code === RejectCode.Muted) {
      // 채금은 서버가 남은 시간을 먼저 알렸다.
      if (code === RejectCode.ChatLimit) this.hud.chat.add('system', text);
      this.hud.chat.restore();
    } else if (this.menu.rejected(code, text)) return;
    else if (this.combat.rejected(code, now)) this.hud.notice.show(text, now);
  }

  private showChat({ channel, id, name, text }: ServerMsgOf<'Chat'>): void {
    if (channel === Channel.Say) {
      this.hud.chat.add(id === this.world.self?.id ? 'mine' : 'say', text, name);
      const speaker = this.world.find(id);
      if (speaker) this.scene.say(speaker, text, performance.now());
    } else if (channel === Channel.Notice && name === OPERATOR) this.hud.announce(text);
    else this.hud.chat.add(channel === Channel.Notice ? 'notice' : 'system', text);
  }

  private sendChat(text: string): boolean {
    const sent = this.connection.send({ type: 'Chat', text });
    if (!sent) this.hud.chat.add('system', '연결이 끊겨 보내지 못했습니다.');
    return sent;
  }

  private connectionChanged(state: ConnectionState): void {
    if (state.phase === 'ended' && state.reason === 'bad_token') {
      const { name, id, guest } = this.account;
      this.account.forget();
      // 가입한 줄 모르는 옛 탭도, 오래되어 지워진 게스트도 같은 답을 받는다.
      if (guest) this.leave(`${name} 캐릭터를 찾을 수 없습니다. 가입했다면 아이디로 로그인해 주세요.`);
      else this.leave('로그인이 풀렸습니다. 다시 로그인해 주세요.', id ?? '');
      return;
    }
    if (state.phase === 'ended' && state.reason === 'deleted') {
      this.account.forget();
      this.leave(WITHDRAWN_TEXT);
      return;
    }
    if (state.phase === 'online') void this.refreshOnline();
    else this.releaseAll();
    this.overlay.show(state);
  }

  private async refreshOnline(): Promise<void> {
    if (document.hidden || !this.connection.kind) return;
    const info = await fetchInfo().catch(() => null);
    if (info) this.hud.setOnline(info.online);
  }

  private listen(): void {
    const { signal } = this.listeners;
    const release = () => this.releaseAll();
    const { canvas } = this.scene;
    window.addEventListener('keydown', (event) => this.keyDown(event), { signal });
    window.addEventListener('keyup', ({ code }) => this.keyUp(code), { signal });
    canvas.addEventListener('pointerdown', (event) => this.pointAt(event), { signal });
    window.addEventListener('blur', release, { signal });
    document.addEventListener('visibilitychange', release, { signal });
    // Firefox는 페이지를 떠나도 WebTransport를 한동안 닫지 않아 캐릭터가 남는다.
    window.addEventListener('pagehide', () => this.connection.close(), { signal });
    window.addEventListener('pageshow', (event) => event.persisted && this.connection.start(), {
      signal,
    });
    window.addEventListener('focusin', (event) => isTyping(event.target) && release(), { signal });
  }

  private keyDown(event: KeyboardEvent): void {
    if (isTyping(event.target)) return;
    if (event.metaKey || event.ctrlKey || event.altKey) {
      // macOS는 Command를 누른 동안 다른 키를 떼도 keyup을 주지 않는다.
      this.releaseAll();
      return;
    }
    const { code } = event;
    const onButton = event.target instanceof HTMLButtonElement;
    if (onButton && (code === 'Enter' || code === 'NumpadEnter' || code === 'Space')) return;
    if (code === 'Enter' || code === 'NumpadEnter') {
      event.preventDefault();
      this.hud.chat.focus();
      return;
    }
    if (this.act(event) || this.keys.press(code, performance.now()) || (!event.repeat && this.menu.press(code))) {
      event.preventDefault();
    }
  }

  /** 싸우는 키가 아니면 false. */
  private act({ code, repeat, shiftKey }: KeyboardEvent): boolean {
    const digit = SKILL_CODE.exec(code);
    if (digit) {
      const place = Number(digit[1]) - 1;
      if (repeat) return true;
      // 무기걸이가 없으면 Shift를 누른 채여도 스킬이다.
      if (shiftKey && this.world.boons.slots > 0) this.takeArm(place);
      else this.useSkill(place);
    } else if (code === MOVE_CODE) {
      if (!repeat) this.useSkill(MOVE_SLOT);
    } else if (code === 'Space') {
      if (!repeat) this.pressAttack(code);
    } else if (code === 'KeyQ') {
      if (!repeat) this.swap();
    } else if (code === 'KeyE' || code === 'KeyR') {
      if (!repeat) this.drink(code === 'KeyE' ? 0 : 1);
    } else if (code === 'Escape') {
      if (!this.menu.dismiss()) this.combat.select(null);
    }
    // 자판만으로도 화면의 단추에 갈 수 있게 Shift+Tab은 브라우저에 맡긴다.
    else if (code === 'Tab' && !shiftKey && this.connection.kind) {
      this.combat.selectNext(({ motion }) => this.scene.isOnScreen(motion));
    } else return false;
    return true;
  }

  private keyUp(code: string): void {
    this.keys.release(code);
    this.attackKey.release(code);
  }

  private releaseAll(): void {
    this.keys.clear();
    this.attackKey.clear();
    this.combat.halt();
  }

  private pointAt({ button, clientX, clientY }: PointerEvent): void {
    if (button !== 0) return;
    const character = this.scene.characterAt(clientX, clientY);
    const { x, y } = this.scene.tileAt(clientX, clientY);
    if (character) this.combat.select(character);
    else this.menu.clickAt(x, y);
  }

  private destroy(): void {
    this.listeners.abort();
    clearInterval(this.onlineTimer);
    this.connection.close();
    this.menu.destroy();
    this.hud.destroy();
    this.overlay.destroy();
  }
}

function isTyping(target: EventTarget | null): boolean {
  return target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
}
