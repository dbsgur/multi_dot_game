/** `crates/protocol`와 같은 바이트를 만든다. 두 구현은 `shared/protocol-vectors.json`으로 맞춰 본다. */

export const PROTOCOL_VERSION = 8;
export const MAX_CHAT_CHARS = 100;

export const Dir = { Down: 0, Up: 1, Left: 2, Right: 3 } as const;
export const Channel = { Say: 0, System: 1, Notice: 2 } as const;
export const PlayerFlag = { Dead: 1, Admin: 2 } as const;
export const HitKind = { Normal: 0, Skill: 1, Heal: 2, OverTime: 3, Blocked: 4 } as const;
export const BossState = { Waiting: 0, Alive: 1 } as const;
/** 이름은 `skills.json`의 `effects[].kind`와 같다. */
export const StatusKind = {
  atk_up: 1,
  def_up: 2,
  atk_down: 3,
  def_down: 4,
  haste: 5,
  slow: 6,
  root: 7,
  stun: 8,
  freeze: 9,
  burn: 10,
  bleed: 11,
  poison: 12,
  taunt: 13,
  reduce: 14,
  shield: 15,
  reflect: 16,
  regen: 17,
  /** `effects`가 아니라 필살기 독의 비가 쓴 사람에게 건다. */
  rain: 18,
} as const;
/** `Extra`는 추가 무기 칸의 첫 번호. 11까지다. */
export const Slot = { Bag: 0, Main: 1, Spare: 2, Armor: 3, Accessory: 4, Extra: 5 } as const;
/** 환생하며 고르는 은혜. */
export const Boon = { Slot: 1, Cooldown: 2, Power: 3, Speed: 4 } as const;
export const ReportReason = { Abuse: 0, Spam: 1, Cheating: 2, Other: 3 } as const;
/** `Focus.band`의 특별한 값. 나머지는 이번 구간에 싸운 무기마다 `1 << (무기 번호 - 1)`을 더한 것이다. */
export const FocusBand = { None: 0, Broken: 0x1ff } as const;
/** `Cooldown.skill`에서 스킬이 아닌 것. */
export const CooldownKey = { Swap: 0, HpPotion: 254, MpPotion: 255 } as const;
export const KickReason = {
  BadToken: 1,
  Version: 2,
  Replaced: 3,
  RateLimit: 4,
  Admin: 5,
  Banned: 6,
  ServerFull: 7,
  Shutdown: 8,
  Slow: 9,
  Deleted: 10,
} as const;
export const RejectCode = {
  OutOfRange: 1,
  NotEnoughMp: 2,
  Cooldown: 3,
  SkillLocked: 4,
  NotInTown: 5,
  NotEnoughGold: 6,
  InventoryFull: 7,
  InCombat: 8,
  LevelTooLow: 9,
  MaxEnhance: 10,
  ChatLimit: 11,
  Muted: 12,
  NoPotion: 13,
  NotFound: 14,
  NoSpare: 15,
  PotionFull: 16,
  AlreadyFull: 17,
  BlockLimit: 18,
  MaxBoon: 19,
} as const;

export class DecodeError extends Error {
  override name = 'DecodeError';
}

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

class Writer {
  private buf = new Uint8Array(64);
  private view = new DataView(this.buf.buffer);
  private len = 0;

  /** `size`바이트를 확보하고 그 시작 위치를 돌려준다. */
  private grow(size: number): number {
    const at = this.len;
    this.len += size;
    if (this.len > this.buf.length) {
      const next = new Uint8Array(Math.max(this.len, this.buf.length * 2));
      next.set(this.buf);
      this.buf = next;
      this.view = new DataView(next.buffer);
    }
    return at;
  }

  u8(value: number): void {
    const at = this.grow(1);
    this.view.setUint8(at, value);
  }

  u16(value: number): void {
    const at = this.grow(2);
    this.view.setUint16(at, value, true);
  }

  i16(value: number): void {
    const at = this.grow(2);
    this.view.setInt16(at, value, true);
  }

  u32(value: number): void {
    const at = this.grow(4);
    this.view.setUint32(at, value, true);
  }

  bytes(value: Uint8Array): void {
    const at = this.grow(value.length);
    this.buf.set(value, at);
  }

  finish(): Uint8Array<ArrayBuffer> {
    return this.buf.slice(0, this.len);
  }
}

class Reader {
  private at = 0;
  private readonly view: DataView;

  constructor(private readonly buf: Uint8Array) {
    this.view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  }

  get done(): boolean {
    return this.at === this.buf.length;
  }

  private take(size: number): number {
    const at = this.at;
    if (at + size > this.buf.length) throw new DecodeError('unexpected end of buffer');
    this.at += size;
    return at;
  }

  u8(): number {
    return this.view.getUint8(this.take(1));
  }

  u16(): number {
    return this.view.getUint16(this.take(2), true);
  }

  i16(): number {
    return this.view.getInt16(this.take(2), true);
  }

  u32(): number {
    return this.view.getUint32(this.take(4), true);
  }

  bytes(size: number): Uint8Array {
    const at = this.take(size);
    return this.buf.subarray(at, at + size);
  }
}

interface Codec<T> {
  put(w: Writer, value: T): void;
  get(r: Reader): T;
}

const u8: Codec<number> = { put: (w, v) => w.u8(v), get: (r) => r.u8() };
const u16: Codec<number> = { put: (w, v) => w.u16(v), get: (r) => r.u16() };
const i16: Codec<number> = { put: (w, v) => w.i16(v), get: (r) => r.i16() };
const u32: Codec<number> = { put: (w, v) => w.u32(v), get: (r) => r.u32() };
const bool: Codec<boolean> = { put: (w, v) => w.u8(v ? 1 : 0), get: (r) => r.u8() !== 0 };

const str: Codec<string> = {
  put(w, value) {
    const bytes = encoder.encode(value);
    if (bytes.length > 0xffff) throw new RangeError('string too long');
    w.u16(bytes.length);
    w.bytes(bytes);
  },
  get(r) {
    const bytes = r.bytes(r.u16());
    try {
      return decoder.decode(bytes);
    } catch {
      throw new DecodeError('invalid utf-8 string');
    }
  },
};

function list<T>(item: Codec<T>): Codec<T[]> {
  return {
    put(w, values) {
      if (values.length > 0xff) throw new RangeError('list too long');
      w.u8(values.length);
      for (const value of values) item.put(w, value);
    },
    get(r) {
      return Array.from({ length: r.u8() }, () => item.get(r));
    },
  };
}

// 필드 순서가 곧 바이트 순서다.
type Fields = Record<string, Codec<any>>;
type ValueOf<F extends Fields> = { [K in keyof F]: F[K] extends Codec<infer T> ? T : never };

function struct<F extends Fields>(fields: F): Codec<ValueOf<F>> {
  const entries = Object.entries(fields);
  return {
    put(w, value) {
      for (const [name, codec] of entries) codec.put(w, value[name]);
    },
    get(r) {
      const out: Record<string, unknown> = {};
      for (const [name, codec] of entries) out[name] = codec.get(r);
      return out as ValueOf<F>;
    },
  };
}

type Messages = Record<string, readonly [op: number, fields: Fields]>;
type Union<M extends Messages> = {
  [K in keyof M]: { type: K } & ValueOf<M[K][1]>;
}[keyof M];

function messages<M extends Messages>(defs: M): Codec<Union<M>> {
  const byName = new Map<string, { op: number; body: Codec<any> }>();
  const byOp = new Map<number, { type: string; body: Codec<any> }>();
  for (const [type, [op, fields]] of Object.entries(defs)) {
    const body = struct(fields);
    byName.set(type, { op, body });
    byOp.set(op, { type, body });
  }
  return {
    put(w, msg) {
      const def = byName.get(msg.type as string)!;
      w.u8(def.op);
      def.body.put(w, msg);
    },
    get(r) {
      const op = r.u8();
      const def = byOp.get(op);
      if (!def) throw new DecodeError(`unknown opcode 0x${op.toString(16)}`);
      return { type: def.type, ...def.body.get(r) };
    },
  };
}

const move = struct({ id: u16, x: i16, y: i16, dir: u8 });
const itemStack = struct({ uid: u32, item: u8, plus: u16, slot: u8 });

const clientMsg = messages({
  Hello: [0x01, { version: u8, token: str }],
  Step: [0x02, { seq: u16, dir: u8 }],
  Chat: [0x03, { text: str }],
  Attack: [0x04, { target: u16 }],
  Skill: [0x05, { skill: u8, target: u16 }],
  Equip: [0x06, { uid: u32, slot: u8 }],
  Unequip: [0x07, { uid: u32 }],
  Sell: [0x08, { uid: u32 }],
  Enhance: [0x09, { uid: u32 }],
  Buy: [0x0a, { entry: u8, count: u8 }],
  UsePotion: [0x0b, { kind: u8 }],
  Ping: [0x0c, { t: u32 }],
  Block: [0x0d, { name: str, on: bool }],
  Report: [0x0e, { name: str, reason: u8, text: str }],
  Swap: [0x0f, { slot: u8 }],
  Rebirth: [0x10, { boon: u8, weapon: u8 }],
  Travel: [0x11, { zone: u8 }],
  Look: [0x12, { look: u32 }],
});

const serverMsg = messages({
  Welcome: [
    0x01,
    {
      version: u8,
      self_id: u16,
      map_hash: u32,
      x: i16,
      y: i16,
      dir: u8,
      guest: bool,
      admin: bool,
      look: u32,
      name: str,
    },
  ],
  EnterPlayer: [
    0x02,
    {
      id: u16,
      x: i16,
      y: i16,
      dir: u8,
      level: u8,
      hp_pct: u8,
      weapon: u8,
      weapon_plus: u16,
      armor: u8,
      accessory: u8,
      flags: u8,
      rebirths: u16,
      step_ms: u16,
      look: u32,
      name: str,
    },
  ],
  EnterMonster: [0x03, { id: u16, kind: u8, x: i16, y: i16, dir: u8, hp_pct: u8 }],
  Leave: [0x04, { ids: list(u16) }],
  Moves: [0x05, { moves: list(move) }],
  StepAck: [0x06, { seq: u16, x: i16, y: i16, ok: bool }],
  Teleport: [0x07, { id: u16, x: i16, y: i16 }],
  Chat: [0x08, { channel: u8, id: u16, name: str, text: str }],
  Stats: [
    0x09,
    {
      level: u8,
      exp: u32,
      exp_need: u32,
      hp: u32,
      max_hp: u32,
      mp: u16,
      max_mp: u16,
      atk: u32,
      def: u16,
      gold: u32,
      hp_potion: u8,
      mp_potion: u8,
    },
  ],
  Hit: [0x0a, { src: u16, dst: u16, amount: u32, kind: u8, hp_pct: u8 }],
  Death: [0x0b, { id: u16 }],
  SkillFx: [0x0c, { src: u16, skill: u8, x: i16, y: i16 }],
  Inventory: [0x0d, { items: list(itemStack) }],
  Loot: [0x0e, { uid: u32, item: u8 }],
  Reward: [0x0f, { exp: u32, gold: u32, help: bool }],
  LevelUp: [0x10, { id: u16, level: u8 }],
  Boss: [0x11, { state: u8, next_in: u16, id: u16, x: i16, y: i16, hp: u32, max_hp: u32 }],
  Cooldown: [0x12, { skill: u8, ms: u32 }],
  Pong: [0x13, { t: u32 }],
  Kick: [0x14, { reason: u8, text: str }],
  Reject: [0x15, { code: u8 }],
  Enhanced: [0x16, { uid: u32, ok: bool, plus: u16 }],
  Status: [0x17, { id: u16, status: u8, value: u8, ms: u16, src: u16 }],
  Weapon: [0x18, { id: u16, item: u8, plus: u16 }],
  Focus: [0x19, { counts: list(u8), band: u16 }],
  Slam: [0x1a, { x: i16, y: i16, radius: u8, ms: u16 }],
  BossPoints: [0x1b, { points: u8, need: u8 }],
  AutoSold: [0x1c, { item: u8, plus: u16, gold: u32 }],
  Blocked: [0x1d, { names: list(str) }],
  Reborn: [0x1e, { id: u16, rebirths: u16, step_ms: u16 }],
  Boons: [0x1f, { slots: u8, speed: u8, cooldowns: list(u8), powers: list(u16) }],
  Visited: [0x20, { zones: u8 }],
  Look: [0x21, { id: u16, look: u32 }],
  Gear: [0x22, { id: u16, armor: u8, accessory: u8 }],
});

type MsgOf<C> = C extends Codec<infer T> ? T : never;
export type ClientMsg = MsgOf<typeof clientMsg>;
export type ServerMsg = MsgOf<typeof serverMsg>;
export type ServerMsgOf<T extends ServerMsg['type']> = Extract<ServerMsg, { type: T }>;

export interface ServerFrame {
  tick: number;
  msgs: ServerMsg[];
}

export function encodeClient(msg: ClientMsg): Uint8Array<ArrayBuffer> {
  const w = new Writer();
  clientMsg.put(w, msg);
  return w.finish();
}

export function decodeClient(buf: Uint8Array): ClientMsg {
  const r = new Reader(buf);
  const msg = clientMsg.get(r);
  if (!r.done) throw new DecodeError('trailing bytes after message');
  return msg;
}

/** 테스트용 가짜 서버가 쓴다. */
export function encodeFrame({ tick, msgs }: ServerFrame): Uint8Array<ArrayBuffer> {
  const w = new Writer();
  w.u32(tick);
  for (const msg of msgs) serverMsg.put(w, msg);
  return w.finish();
}

export function decodeFrame(buf: Uint8Array): ServerFrame {
  const r = new Reader(buf);
  const tick = r.u32();
  const msgs: ServerMsg[] = [];
  while (!r.done) msgs.push(serverMsg.get(r));
  return { tick, msgs };
}
