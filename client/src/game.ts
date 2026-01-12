import { HeldKeys } from './game/held-keys';
import type { WorldMap } from './game/map';
import { World } from './game/world';
import { WEBSOCKET_URL, fetchInfo } from './net/api';
import { Connection, type ConnectionState } from './net/connection';
import { Channel, RejectCode, type ServerFrame, type ServerMsgOf } from './net/protocol';
import type { Dial } from './net/transport';
import { REJECT_TEXT } from './reject-text';
import type { Scene } from './render/scene';
import { type SavedCharacter, forgetCharacter } from './saved-character';
import { ConnectionOverlay } from './ui/connection-overlay';
import { Hud } from './ui/hud';

const HUD_EVERY_MS = 200;
const ONLINE_EVERY_MS = 30_000;

interface GameOptions {
  root: HTMLElement;
  map: WorldMap;
  scene: Scene;
  dial: Dial;
  character: SavedCharacter;
}

/** 접속부터 나갈 때까지. 입력, 통신, 상태, 화면을 잇는다. */
export class Game {
  readonly world: World;
  readonly connection: Connection;
  /** 처음 화면으로 돌아갈 때 끝난다. 값은 거기서 보여 줄 안내다. */
  readonly finished: Promise<string | null>;

  private readonly keys = new HeldKeys();
  private readonly hud: Hud;
  private readonly overlay: ConnectionOverlay;
  private readonly scene: Scene;
  private readonly character: SavedCharacter;
  private readonly listeners = new AbortController();
  private readonly onlineTimer: ReturnType<typeof setInterval>;
  private hudUpdatedAt = 0;
  private leave!: (notice: string | null) => void;

  constructor({ root, map, scene, dial, character }: GameOptions) {
    this.scene = scene;
    this.character = character;
    this.world = new World(map);
    this.finished = new Promise((resolve) => {
      this.leave = (notice) => {
        this.destroy();
        resolve(notice);
      };
    });
    this.hud = new Hud(root, map, (text) => this.sendChat(text));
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
    const { me } = this.world;
    const dir = this.keys.dir(now);
    if (dir !== null && this.connection.kind) {
      const step = me.step(dir, now);
      if (step) {
        this.keys.consumeTap();
        this.connection.send({ type: 'Step', ...step });
      }
    }
    if (this.world.self) this.scene.draw(me.pose(now), this.world, now);
    if (now - this.hudUpdatedAt >= HUD_EVERY_MS) {
      this.hudUpdatedAt = now;
      this.hud.update(this.world, this.connection.rtt);
    }
  }

  private receive(frame: ServerFrame): void {
    this.world.apply(frame, performance.now());
    for (const msg of frame.msgs) {
      if (msg.type === 'Chat') this.showChat(msg);
      else if (msg.type === 'Reject') {
        this.hud.chat.add('system', REJECT_TEXT[msg.code] ?? '요청이 거절되었습니다.');
        if (msg.code === RejectCode.ChatLimit) this.hud.chat.restore();
      }
    }
  }

  private showChat({ channel, id, name, text }: ServerMsgOf<'Chat'>): void {
    if (channel === Channel.Say) {
      this.hud.chat.add(id === this.world.self?.id ? 'mine' : 'say', text, name);
      this.scene.say(id, text, performance.now());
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
    else this.keys.clear();
    this.overlay.show(state);
  }

  private async refreshOnline(): Promise<void> {
    if (document.hidden || !this.connection.kind) return;
    const info = await fetchInfo().catch(() => null);
    if (info) this.hud.setOnline(info.online);
  }

  private listen(): void {
    const { signal } = this.listeners;
    const release = () => this.keys.clear();
    window.addEventListener('keydown', (event) => this.keyDown(event), { signal });
    window.addEventListener('keyup', ({ code }) => this.keys.release(code), { signal });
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
      this.keys.clear();
      return;
    }
    if (event.code === 'Enter' || event.code === 'NumpadEnter') {
      if (event.target instanceof HTMLButtonElement) return;
      event.preventDefault();
      this.hud.chat.focus();
      return;
    }
    if (this.keys.press(event.code, performance.now())) event.preventDefault();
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
