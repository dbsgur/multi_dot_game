import { describe, expect, it } from 'vitest';
import vectors from '@shared/protocol-vectors.json' with { type: 'json' };
import {
  type ClientMsg,
  DecodeError,
  PROTOCOL_VERSION,
  type ServerMsg,
  decodeClient,
  decodeFrame,
  encodeClient,
  encodeFrame,
} from './protocol';

function fromHex(hex: string): Uint8Array {
  return Uint8Array.from(hex.match(/../g) ?? [], (byte) => Number.parseInt(byte, 16));
}

function toHex(bytes: Uint8Array): string {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

/** Rust `{:?}` 출력과 같은 문자열을 만들어 필드 이름, 순서, 값을 한꺼번에 비교한다. */
function rustDebug(value: unknown, structName = ''): string {
  if (Array.isArray(value)) {
    return `[${value.map((item) => rustDebug(item, elementName(item))).join(', ')}]`;
  }
  if (typeof value === 'object' && value !== null) {
    const fields = Object.entries(value)
      .filter(([name]) => name !== 'type')
      .map(([name, field]) => `${name}: ${rustDebug(field)}`);
    return fields.length > 0 ? `${structName} { ${fields.join(', ')} }` : structName;
  }
  return typeof value === 'string' ? JSON.stringify(value) : String(value);
}

function elementName(item: unknown): string {
  if (typeof item !== 'object' || item === null) return '';
  return 'uid' in item ? 'ItemStack' : 'Move';
}

const TICK = '2a000000';

// 새 메시지를 추가하고 예시를 빠뜨리면 타입 검사에서 걸린다.
const clientTypes: Record<ClientMsg['type'], true> = {
  Hello: true, Step: true, Chat: true, Attack: true, Skill: true, Equip: true, Unequip: true,
  Sell: true, Enhance: true, Buy: true, UsePotion: true, Ping: true, Block: true, Report: true,
  Swap: true, Rebirth: true, Travel: true, Look: true,
};
const serverTypes: Record<ServerMsg['type'], true> = {
  Welcome: true, EnterPlayer: true, EnterMonster: true, Leave: true, Moves: true, StepAck: true,
  Teleport: true, Chat: true, Stats: true, Hit: true, Death: true, SkillFx: true, Inventory: true,
  Loot: true, Reward: true, LevelUp: true, Boss: true, Cooldown: true, Pong: true, Kick: true,
  Reject: true, Enhanced: true, Status: true, Weapon: true, Focus: true, Slam: true, BossPoints: true,
  AutoSold: true, Blocked: true, Reborn: true, Boons: true, Visited: true, Look: true, Gear: true,
};

describe('표준 예시', () => {
  // 예시는 Rust가 만든다. 한쪽만 번호를 올리면 아무도 접속하지 못한다.
  it('프로토콜 번호가 서버와 같다', () => {
    expect(decodeClient(fromHex(vectors.client[0]!.hex))).toMatchObject({
      type: 'Hello',
      version: PROTOCOL_VERSION,
    });
  });

  it.each(vectors.client)('client $debug', ({ hex, debug }) => {
    const msg = decodeClient(fromHex(hex));
    expect(rustDebug(msg, msg.type)).toBe(debug);
    expect(toHex(encodeClient(msg))).toBe(hex);
  });

  it.each(vectors.server)('server $debug', ({ hex, debug }) => {
    const { tick, msgs } = decodeFrame(fromHex(TICK + hex));
    expect(tick).toBe(42);
    expect(msgs).toHaveLength(1);
    expect(rustDebug(msgs[0], msgs[0]!.type)).toBe(debug);
    expect(toHex(encodeFrame({ tick, msgs }))).toBe(TICK + hex);
  });

  it('모든 메시지가 예시에 들어 있다', () => {
    const names = (list: { debug: string }[]) =>
      [...new Set(list.map(({ debug }) => debug.split(' ')[0]))].sort();
    expect(names(vectors.client)).toEqual(Object.keys(clientTypes).sort());
    expect(names(vectors.server)).toEqual(Object.keys(serverTypes).sort());
  });

  it('한 프레임에 담긴 여러 메시지를 순서대로 읽는다', () => {
    const { msgs } = decodeFrame(fromHex(TICK + vectors.server.map(({ hex }) => hex).join('')));
    expect(msgs.map((msg) => rustDebug(msg, msg.type))).toEqual(
      vectors.server.map(({ debug }) => debug),
    );
  });
});

describe('잘못된 입력', () => {
  it('잘린 메시지는 오류다', () => {
    for (const { hex } of vectors.client) {
      const bytes = fromHex(hex);
      for (let len = 0; len < bytes.length; len++) {
        expect(() => decodeClient(bytes.subarray(0, len))).toThrow(DecodeError);
      }
    }
  });

  it('모르는 번호, 남는 바이트, 잘못된 UTF-8은 오류다', () => {
    expect(() => decodeClient(fromHex('ff'))).toThrow('unknown opcode');
    expect(() => decodeClient(fromHex('04010200'))).toThrow('trailing bytes');
    expect(() => decodeClient(fromHex('030100ff'))).toThrow('invalid utf-8');
  });

  it('큰 버퍼의 일부만 넘겨도 그 범위만 읽는다', () => {
    const whole = fromHex(`ffff${TICK}0b0900ffff`);
    expect(decodeFrame(whole.subarray(2, 9))).toEqual({
      tick: 42,
      msgs: [{ type: 'Death', id: 9 }],
    });
  });
});
