import type { Account } from '../account';
import { TALK_KEY, kindOf } from '../game/data';
import type { WorldMap } from '../game/map';
import type { Npc, Npcs } from '../game/npcs';
import type { World } from '../game/world';
import { isInTown } from '../game/zones';
import { type ClientMsg, HitKind, RejectCode, type ServerMsg, Slot } from '../net/protocol';
import type { Sheet } from '../render/sheet';
import { markNudged, wasNudged } from '../saved-character';
import { Nudge } from './account-nudge';
import { AccountWindow } from './account-window';
import { Toasts } from './bag-toasts';
import { BagWindow } from './bag-window';
import { GearLock } from './gear-lock';
import { MenuBar } from './menu-bar';
import { MapWindow } from './map-window';
import { BlockedWindow } from './menu-blocked';
import type { MenuContext } from './menu-context';
import { LookWindow } from './look-window';
import { HelpWindow } from './menu-help';
import { NameMenu } from './menu-name';
import { NpcPrompt } from './menu-prompt';
import { ReportWindow } from './menu-report';
import type { GameWindow } from './menu-window';
import { RebirthWindow } from './rebirth-window';
import { ShopWindow } from './shop-window';
import { SmithWindow } from './smith-window';
import { Tooltip } from './tooltip';

const NUDGE_SHOW_MS = 40_000;
/** 화면이 아는 것과 달라진 장비를 다루려 했다. */
const STALE_TEXT = '이미 바뀐 장비입니다.';
/** 장비를 다루다 나올 수 있는 거절. */
const GEAR_REJECTS: ReadonlySet<number> = new Set([
  RejectCode.NotEnoughGold, RejectCode.InventoryFull, RejectCode.InCombat, RejectCode.LevelTooLow,
  RejectCode.MaxEnhance, RejectCode.PotionFull,
]);
/** 싸울 수 없는 안전지대에서는 이것도 사고팔고 강화하다 나온 거절이다. */
const TRADE_REJECTS: ReadonlySet<number> = new Set([
  ...GEAR_REJECTS, RejectCode.NotFound, RejectCode.OutOfRange, RejectCode.NotInTown,
]);

interface MenuOptions {
  sheet: Sheet;
  map: WorldMap;
  /** 맵 전체를 칠한 그림. */
  picture: HTMLCanvasElement;
  world: World;
  account: Account;
  /** 보내지 못했으면 false. */
  send(msg: ClientMsg): boolean;
  /** 화면 아래의 한 줄 안내. */
  notify(text: string): void;
  /** 바로 이동해 도착했다. */
  arrived(): void;
  /** 처음 화면으로 간다. `loginAs`는 거기서 다시 로그인할 아이디. */
  leave(notice: string | null, loginAs?: string): void;
}

/** 가방, 상점, 대장간, 환생, 지도, 계정처럼 게임 위에 뜨는 창들. 한 번에 하나만 열린다. */
export class Menu {
  readonly bar: MenuBar;
  /** 창과 알림. 게임 화면 위에 얹는다. */
  readonly layers: HTMLElement[];
  private readonly windows;
  private readonly tooltip = new Tooltip();
  private readonly toasts: Toasts;
  private readonly names: NameMenu;
  private readonly prompt = new NpcPrompt((npc) => this.talk(npc));
  private readonly npcs: Npcs;
  private readonly nudge: Nudge;
  /** 얻은 뒤 아직 가방에서 보지 않은 장비. */
  private readonly fresh = new Set<number>();
  private readonly lock = new GearLock(() => this.lockChanged());
  private current: GameWindow | null = null;
  /** 손에 든 무기의 uid. */
  private held: number | undefined;
  /** 아직 바꿀 수 없다고 창에 알렸다. 그 뒤에 무기가 바뀌면 거둔다. */
  private saidTooSoon = false;

  constructor(private readonly options: MenuOptions) {
    const { sheet, map, picture, world, account, send } = options;
    const context: MenuContext = { sheet, world, tooltip: this.tooltip, lock: this.lock, send };
    const closed = () => this.closed();
    this.npcs = map.npcs;
    this.nudge = new Nudge(wasNudged(account.name));
    this.toasts = new Toasts(sheet);
    this.windows = {
      bag: new BagWindow(context, this.fresh, closed),
      shop: new ShopWindow(context, closed),
      smith: new SmithWindow(context, closed),
      rebirth: new RebirthWindow(context, () => account.guest, closed),
      map: new MapWindow(context, picture, closed),
      look: new LookWindow(context, closed),
      help: new HelpWindow(closed),
      blocked: new BlockedWindow(
        world,
        {
          unblock: (name) => send({ type: 'Block', name, on: false }),
          report: (name) => this.report(name),
        },
        closed,
      ),
      report: new ReportWindow((name, reason, text) => send({ type: 'Report', name, reason, text }), closed),
      account: new AccountWindow(
        () => ({
          name: account.name,
          guest: account.guest,
          account: account.id,
          blocked: world.blocked.length,
        }),
        {
          register: (credentials) => account.register(credentials),
          changePassword: (old, next) => account.changePassword(old, next),
          logout: async () => {
            await account.logout();
            options.leave(null, account.id ?? '');
          },
          withdraw: async (password) => {
            await account.withdraw(password);
            options.leave(WITHDRAWN_TEXT);
          },
          leave: () => options.leave(null),
          showBlocked: () => this.show(this.windows.blocked),
        },
        closed,
      ),
    };
    this.names = new NameMenu({
      isBlocked: (name) => world.blocked.includes(name),
      block: (name, on) => {
        if (send({ type: 'Block', name, on })) options.notify(on ? `${name} 님의 말을 차단합니다.` : `${name} 님의 차단을 풉니다.`);
      },
      report: (name) => this.report(name),
    });
    this.bar = new MenuBar(sheet, {
      bag: () => this.toggle(this.windows.bag),
      account: () => this.toggle(this.windows.account),
      help: () => this.toggle(this.windows.help),
      rebirth: () => this.toggle(this.windows.rebirth),
      look: () => this.toggle(this.windows.look),
    });
    this.layers = [
      this.prompt.element,
      this.toasts.element,
      ...Object.values(this.windows).map(({ element }) => element),
      this.names.element,
      this.tooltip.element,
    ];
  }

  /** 창을 여닫는 키면 true. */
  press(code: string): boolean {
    const { bag, help, account, rebirth, look } = this.windows;
    if (code === 'KeyI' || code === 'KeyB') this.toggle(bag);
    else if (code === 'KeyH') this.toggle(help);
    else if (code === 'KeyP') this.toggle(account);
    else if (code === 'KeyO') this.toggle(rebirth);
    else if (code === 'KeyL') this.toggle(look);
    else if (code === 'KeyM') this.toggleMap();
    else if (code === `Key${TALK_KEY}`) this.talkNearby();
    else return false;
    return true;
  }

  toggleMap(): void {
    this.toggle(this.windows.map);
  }

  /** 가장 위에 열린 것 하나를 닫는다. 열린 것이 없으면 false. */
  dismiss(): boolean {
    if (this.names.isOpen) this.names.close();
    else if (this.current) this.current.close();
    else return false;
    return true;
  }

  /** 맵 위의 점을 눌렀다. 상점 주인이나 대장장이면 말을 걸고 true. */
  clickAt(x: number, y: number): boolean {
    const npc = this.npcs.at(x, y);
    if (npc) this.talk(npc);
    return npc !== null;
  }

  /** 대화창에서 이름을 눌렀다. */
  openName(name: string, anchor: HTMLElement, byKeyboard: boolean): void {
    this.names.open(name, anchor, byKeyboard);
  }

  receive(msg: ServerMsg, now: number): void {
    const { world, account } = this.options;
    const { bag, shop, smith, rebirth, map, look } = this.windows;
    const me = world.self?.id;
    switch (msg.type) {
      case 'Welcome':
        account.guest = msg.guest;
        // 끊긴 동안의 답은 오지 않는다.
        this.lock.answered();
        shop.rejected();
        smith.rejected();
        rebirth.answered();
        map.answered();
        look.answered();
        account.wear(msg.look);
        break;
      case 'Look':
        if (msg.id !== me) break;
        account.wear(msg.look);
        look.changed();
        break;
      case 'Teleport':
        if (msg.id !== me || !map.waiting) break;
        map.answered();
        map.close();
        this.options.arrived();
        break;
      case 'Reborn':
        if (msg.id !== me) break;
        rebirth.answered();
        rebirth.close();
        break;
      case 'Death':
        if (msg.id !== me) break;
        rebirth.answered();
        map.answered();
        break;
      case 'Inventory': {
        this.lock.answered();
        const held = world.worn(Slot.Main);
        if (held && world.self) account.carry(kindOf(held.item), world.self);
        if (this.saidTooSoon && held?.uid !== this.held) {
          this.saidTooSoon = false;
          bag.say('');
        }
        this.held = held?.uid;
        this.toasts.checkBag(world.inventory);
        this.refresh();
        break;
      }
      case 'Stats':
        this.refresh();
        break;
      case 'Loot':
        this.fresh.add(msg.uid);
        this.toasts.loot(msg);
        if (bag.isOpen) bag.refresh(true);
        break;
      case 'AutoSold':
        this.toasts.autoSold(msg);
        break;
      case 'Enhanced':
        smith.enhanced(msg);
        break;
      case 'LevelUp':
        if (msg.id === me) this.nudge.levelUp(now);
        break;
      case 'Hit':
        if (msg.kind !== HitKind.Heal && (msg.src === me || msg.dst === me)) this.nudge.fought(now);
        break;
      case 'SkillFx':
        if (msg.src === me) this.nudge.fought(now);
        break;
    }
  }

  /** 창에서 한 일이 거절됐으면 이유를 보이고 true. */
  rejected(code: number, reason: string): boolean {
    const { bag, shop, smith, rebirth, map, look } = this.windows;
    const { current, lock } = this;
    const asking = [rebirth, map, look].find(({ waiting }) => waiting);
    if (asking) {
      const text = asking.rejected(code, reason);
      if (current !== asking) this.options.notify(text);
      return true;
    }
    // 싸우다가도 나오는 이유라, 장비를 바꿔 달라고 하고 기다리던 중일 때만 장비의 것으로 본다.
    const stale = code === RejectCode.NotFound && lock.waiting;
    const tooSoon = code === RejectCode.Cooldown && lock.waiting;
    lock.answered();
    if (current === shop || current === smith) {
      if (!TRADE_REJECTS.has(code)) return false;
      (current as ShopWindow | SmithWindow).rejected();
    } else if (stale && current !== bag) {
      this.options.notify(STALE_TEXT);
      return true;
    } else if (current !== bag || !(stale || tooSoon || GEAR_REJECTS.has(code))) return false;
    current.say(code === RejectCode.NotFound ? STALE_TEXT : reason, 'bad');
    this.saidTooSoon = tooSoon;
    return true;
  }

  update(now: number): void {
    const { world, account } = this.options;
    const { self, stats, me } = world;
    if (!self || !stats) return;
    const inTown = isInTown(me.x, me.y);
    const { shop, smith } = this.windows;
    if (!inTown && (shop.isOpen || smith.isOpen)) {
      this.closeCurrent();
      this.options.notify('안전 구역을 벗어나 창을 닫았습니다.');
    }
    this.refresh();
    this.tooltip.sync();
    this.bar.update(world, this.fresh.size > 0);
    this.prompt.update(inTown && !self.dead && !this.current ? this.npcs.near(me.x, me.y) : null);
    // 창을 보고 있을 때 끼어들지 않는다.
    if (this.current) return;
    if (!this.nudge.due({ now, guest: account.guest, level: stats.level, inTown, dead: self.dead })) return;
    markNudged(account.name);
    this.toasts.ask(
      `${stats.level}레벨이 되었습니다. 가입하면 이 캐릭터 그대로 다른 컴퓨터에서도 이어 할 수 있습니다.`,
      NUDGE_SHOW_MS,
      [
        { label: '가입하기', run: () => this.show(this.windows.account) },
        { label: '나중에' },
      ],
    );
  }

  destroy(): void {
    this.names.close(false);
  }

  private refresh(): void {
    this.current?.refresh();
  }

  private lockChanged(): void {
    const { bag, shop, smith } = this.windows;
    if (this.current === bag || this.current === shop || this.current === smith) this.current.refresh(true);
  }

  private toggle(window: GameWindow): void {
    if (window.isOpen) window.close();
    else this.show(window);
  }

  private show(window: GameWindow): void {
    // 접속하는 중에는 보여 줄 것이 없다.
    if (!this.options.world.stats) return;
    this.closeCurrent();
    this.current = window;
    window.open();
    this.prompt.update(null);
    if (window === this.windows.account) this.toasts.answered();
  }

  private report(name: string): void {
    this.closeCurrent();
    this.current = this.windows.report;
    this.windows.report.openFor(name);
  }

  private closeCurrent(): void {
    this.current?.close();
  }

  private closed(): void {
    this.current = null;
    this.tooltip.hide();
  }

  private talkNearby(): void {
    const { shop, smith } = this.windows;
    if (shop.isOpen || smith.isOpen) {
      this.closeCurrent();
      return;
    }
    const { me } = this.options.world;
    const npc = this.npcs.near(me.x, me.y);
    if (npc) this.talk(npc);
    else this.options.notify('상점 주인이나 대장장이 가까이에서 누르세요.');
  }

  private talk({ kind }: Npc): void {
    const { me, self } = this.options.world;
    if (self?.dead) return;
    if (isInTown(me.x, me.y)) this.show(this.windows[kind]);
    else this.options.notify('안전 구역에 들어가야 이야기할 수 있습니다.');
  }
}

export const WITHDRAWN_TEXT = '캐릭터와 계정을 지웠습니다. 함께해 주셔서 고맙습니다.';
