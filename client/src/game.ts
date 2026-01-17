import { Combat, type Order, Refusal } from './game/combat';
import { HeldAttack, HeldKeys } from './game/held-keys';
import type { WorldMap } from './game/map';
import { World } from './game/world';
import { WEBSOCKET_URL, fetchInfo } from './net/api';
import { Connection, type ConnectionState } from './net/connection';
import { Channel, RejectCode, type ServerFrame, type ServerMsgOf } from './net/protocol';
import type { Dial } from './net/transport';
import { REJECT_TEXT } from './reject-text';
import type { Scene } from './render/scene';
import type { Sheet } from './render/sheet';
import { type SavedCharacter, forgetCharacter } from './saved-character';
import { ConnectionOverlay } from './ui/connection-overlay';
import { Hud } from './ui/hud';

const HUD_EVERY_MS = 200;
const ONLINE_EVERY_MS = 30_000;

/** 스킬 단추의 순서대로. */
const SKILL_CODES: Readonly<Record<string, number>> = {
  Digit1: 0,
  Digit2: 1,
  Digit3: 2,
  Numpad1: 0,
  Numpad2: 1,
  Numpad3: 2,
};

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
  /** 처음 화면으로 돌아갈 때 끝난다. 값은 거기서 보여 줄 안내다. */
  readonly finished: Promise<string | null>;

  private readonly keys = new HeldKeys();
  private readonly attackKey = new HeldAttack();
  /** 누르고 있는 동안 같은 이유를 되풀이해 알리지 않게 기억한다. */
  private saidRefusal: number | null = null;
  private readonly hud: Hud;
  private readonly overlay: ConnectionOverlay;
  private readonly scene: Scene;
  private readonly character: SavedCharacter;
  private readonly listeners = new AbortController();
  private readonly onlineTimer: ReturnType<typeof setInterval>;
  private hudUpdatedAt = 0;
  private leave!: (notice: string | null) => void;

  constructor({ root, map, sheet, scene, dial, character }: GameOptions) {
    this.scene = scene;
    this.character = character;
    this.world = new World(map);
    this.combat = new Combat(this.world);
    this.finished = new Promise((resolve) => {
      this.leave = (notice) => {
        this.destroy();
        resolve(notice);
      };
    });
    this.hud = new Hud({
      root,
      map,
      sheet,
      job: character.job,
      onSend: (text) => this.sendChat(text),
      actions: {
        holdAttack: (held) => (held ? this.pressAttack('button') : this.attackKey.release('button')),
        skill: (slot) => this.useSkill(slot),
      },
    });
    this.overlay = new ConnectionOverlay(root, {
      reconnect: () => this.connection.start(),
      leave: () => this.leave(null),
    });
    this.connection = new Connection({
      token: character.token,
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

  frame(now: number): void {
    const { world, combat } = this;
    if (this.connection.kind) {
      this.walk(now);
      this.attack(now);
    }
    if (world.self) this.scene.draw(world.me.pose(now), world, combat.target, now);
    if (now - this.hudUpdatedAt >= HUD_EVERY_MS) {
      this.hudUpdatedAt = now;
      this.hud.update(world, combat, this.connection.rtt, now);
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
    this.carryOut(order, now);
  }

  private pressAttack(source: string): void {
    if (this.attackKey.press(source, performance.now())) this.saidRefusal = null;
  }

  private useSkill(slot: number): void {
    if (!this.connection.kind) return;
    const now = performance.now();
    const order = this.combat.skill(slot, now);
    if (order) this.carryOut(order, now);
  }

  private carryOut(order: Order, now: number): void {
    if (order.type === 'Refused') this.hud.notice.show(REJECT_TEXT[order.reason]!, now);
    else this.connection.send(order);
  }

  private receive(frame: ServerFrame): void {
    const now = performance.now();
    this.world.apply(frame, now);
    for (const msg of frame.msgs) {
      this.combat.apply(msg, now);
      if (msg.type === 'Chat') this.showChat(msg);
      else if (msg.type === 'Reject') this.showReject(msg.code, now);
      else if (msg.type === 'LevelUp' && msg.id === this.world.self?.id) this.hud.levelUp(msg.level);
      // 맞거나 스킬을 쓴 것은 다음 갱신까지 기다리지 않고 바로 보여 준다.
      else if (msg.type === 'Stats' || msg.type === 'Cooldown') this.hudUpdatedAt = -Infinity;
    }
  }

  private showReject(code: number, now: number): void {
    const text = REJECT_TEXT[code] ?? '요청이 거절되었습니다.';
    if (code === RejectCode.ChatLimit || code === RejectCode.Muted) {
      this.hud.chat.add('system', text);
      if (code === RejectCode.ChatLimit) this.hud.chat.restore();
    } else if (this.combat.rejected(code, now)) this.hud.notice.show(text, now);
  }

  private showChat({ channel, id, name, text }: ServerMsgOf<'Chat'>): void {
    if (channel === Channel.Say) {
      this.hud.chat.add(id === this.world.self?.id ? 'mine' : 'say', text, name);
      const speaker = this.world.find(id);
      if (speaker) this.scene.say(speaker, text, performance.now());
    } else {
      this.hud.chat.add(channel === Channel.Notice ? 'notice' : 'system', text);
    }
  }

  private sendChat(text: string): boolean {
    const sent = this.connection.send({ type: 'Chat', text });
    if (!sent) this.hud.chat.add('system', '연결이 끊겨 보내지 못했습니다.');
    return sent;
  }

  private connectionChanged(state: ConnectionState): void {
    if (state.phase === 'ended' && state.reason === 'bad_token') {
      const { token, name } = this.character;
      forgetCharacter(token);
      this.leave(`${name} 캐릭터를 찾을 수 없습니다.`);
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
    if (this.act(event) || this.keys.press(code, performance.now())) event.preventDefault();
  }

  /** 싸우는 키가 아니면 false. */
  private act({ code, repeat, shiftKey }: KeyboardEvent): boolean {
    const slot = SKILL_CODES[code];
    if (slot !== undefined) {
      if (!repeat) this.useSkill(slot);
    } else if (code === 'Space') this.pressAttack(code);
    else if (code === 'Escape') this.combat.select(null);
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
  }

  private pointAt({ button, clientX, clientY }: PointerEvent): void {
    if (button !== 0) return;
    const monster = this.scene.monsterAt(clientX, clientY);
    if (monster) this.combat.select(monster);
  }

  private destroy(): void {
    this.listeners.abort();
    clearInterval(this.onlineTimer);
    this.connection.close();
    this.hud.destroy();
    this.overlay.destroy();
  }
}

function isTyping(target: EventTarget | null): boolean {
  return target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
}
