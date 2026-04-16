import { describe, expect, it } from 'vitest';
import {
  DEFAULT_LOOK,
  LOOK_FIELDS,
  type LookParts,
  describeLook,
  isValidLook,
  packLook,
  randomLook,
  unpackLook,
} from './look';

const last = Object.fromEntries(
  LOOK_FIELDS.map(({ key, options }) => [key, options.length - 1]),
) as unknown as LookParts;

describe('모습을 한 수에 묶기', () => {
  it('서버와 같은 자리에 묶는다', () => {
    const parts = { race: 2, sex: 1, hair: 3, hairColor: 4, outfit: 1, outfitColor: 5 };
    expect(packLook(parts)).toBe(2 | (1 << 2) | (3 << 3) | (4 << 8) | (1 << 12) | (5 << 14));
  });

  it('자리가 겹치지 않고 목록이 제 자리에 다 들어간다', () => {
    let used = 0;
    for (const { shift, bits, options } of LOOK_FIELDS) {
      const mask = ((1 << bits) - 1) << shift;
      expect(used & mask).toBe(0);
      used |= mask;
      expect(options.length).toBeGreaterThan(0);
      expect(options.length).toBeLessThanOrEqual(1 << bits);
    }
  });

  it('묶었다 풀면 그대로다', () => {
    expect(unpackLook(packLook(last))).toEqual(last);
    expect(unpackLook(DEFAULT_LOOK)).toEqual({
      race: 0, sex: 0, hair: 0, hairColor: 0, outfit: 0, outfitColor: 0,
    });
  });

  it('기본 모습과 목록의 끝은 받아 주고, 목록을 넘거나 남는 비트가 있으면 받지 않는다', () => {
    expect(isValidLook(DEFAULT_LOOK)).toBe(true);
    expect(isValidLook(packLook(last))).toBe(true);
    expect(isValidLook(packLook({ ...last, sex: 0 }) | (1 << 18))).toBe(false);
    expect(isValidLook(0x80000000)).toBe(false);
    expect(isValidLook(-1)).toBe(false);
    expect(isValidLook(1.5)).toBe(false);
    for (const { key, shift, bits, options } of LOOK_FIELDS) {
      if (options.length === 1 << bits) continue;
      expect(isValidLook(options.length << shift), key).toBe(false);
    }
  });

  it('목록에 없는 번호는 첫 번째 것으로 읽어 그림이 멈추지 않는다', () => {
    const { shift, options } = LOOK_FIELDS.find(({ key }) => key === 'race')!;
    expect(unpackLook(options.length << shift).race).toBe(0);
  });

  it('무작위로 고른 것은 언제나 받아 주는 값이고, 목록의 끝까지 고른다', () => {
    expect(randomLook(() => 0)).toBe(DEFAULT_LOOK);
    expect(randomLook(() => 0.9999)).toBe(packLook(last));
    for (let i = 0; i < 50; i++) expect(isValidLook(randomLook())).toBe(true);
  });

  it('고른 것의 이름을 차례로 읽어 준다', () => {
    const names = LOOK_FIELDS.map(({ options }) => options[0]!.name);
    expect(describeLook(DEFAULT_LOOK)).toBe(
      `${names[0]} ${names[1]}, ${names[2]} ${names[3]}, ${names[4]} ${names[5]}`,
    );
  });
});
