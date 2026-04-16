import { beforeEach, describe, expect, it } from 'vitest';
import { FigureTextures, type Held } from './figure-textures';

/** `weapon`번 무기를 들고 `armor`를 입은 차림. */
const worn = (weapon: number, armor = 0) => ({ weapon, armor, accessory: 0 });
const ARMOR = 55;

/** 그리는 데 `COST`만큼 걸리는 가짜 그림. */
const COST = 3;

class FakeSet implements Held {
  holders = 0;
  ready = false;
  destroyed = false;

  constructor(
    readonly key: string,
    private readonly spend: () => void,
  ) {}

  build(): void {
    this.ready = true;
    this.spend();
  }

  destroy(): void {
    this.destroyed = true;
  }
}

describe('모습과 장비마다의 사람 그림', () => {
  let now: number;
  let figures: FigureTextures<FakeSet>;

  beforeEach(() => {
    now = 0;
    figures = new FigureTextures(
      (key) => new FakeSet(key, () => (now += COST)),
      () => now,
    );
  });

  it('같은 모습이 같은 것을 끼면 한 벌을 나눠 쓰고, 모습이나 무기가 다르면 따로 그린다', () => {
    const first = figures.hold(5, worn(2));
    expect(figures.hold(5, worn(2))).toBe(first);
    expect(first.holders).toBe(2);
    expect(figures.hold(5, worn(3))).not.toBe(first);
    figures.tick();
    expect(figures.hold(6, worn(2))).not.toBe(first);
    expect(figures.size).toBe(3);
  });

  it('갑옷이나 장신구가 다르면 따로 그리고, 없는 장비를 끼었다고 오면 끼지 않은 것과 한 벌을 쓴다', () => {
    const bare = figures.hold(5, worn(2));
    expect(figures.hold(5, worn(2, ARMOR))).not.toBe(bare);
    expect(figures.hold(5, { ...worn(2), accessory: 61 })).not.toBe(bare);
    figures.tick();
    expect(figures.hold(5, worn(2, 255))).toBe(bare);
    // 갑옷 자리에 무기가 오면 갑옷이 아니다.
    expect(figures.hold(5, worn(2, 3))).toBe(bare);
    expect(figures.keys().sort()).toEqual(['5/2/0/0', '5/2/0/61', `5/2/${ARMOR}/0`]);
  });

  it('한 프레임에 그릴 시간을 넘기면 나머지는 다음 프레임들에 찾은 차례대로 그린다', () => {
    const sets = [1, 2, 3, 4, 5].map((look) => figures.hold(look, worn(1)));
    expect(sets.map((set) => set.ready)).toEqual([true, true, false, false, false]);
    figures.tick();
    expect(sets.map((set) => set.ready)).toEqual([true, true, true, true, false]);
    figures.tick();
    expect(sets.every((set) => set.ready)).toBe(true);
    expect(figures.keys()).toHaveLength(5);
  });

  it('급한 것은 시간이 남지 않아도 그 자리에서 그린다', () => {
    figures.hold(1, worn(1));
    figures.hold(2, worn(1));
    expect(figures.hold(3, worn(1)).ready).toBe(false);
    expect(figures.hold(4, worn(1), true).ready).toBe(true);
    // 기다리던 것을 급하게 다시 찾아도 그린다.
    expect(figures.hold(3, worn(1), true).ready).toBe(true);
  });

  it('아무도 쓰지 않게 된 그림은 얼마 동안 남겨 두어, 무기를 번갈아 들어도 다시 그리지 않는다', () => {
    const katana = figures.hold(1, worn(2), true);
    figures.release(katana);
    expect(katana.destroyed).toBe(false);
    expect(figures.hold(1, worn(2), true)).toBe(katana);
    expect(now).toBe(COST);
  });

  it('쉬는 그림이 많아지면 오래 쉰 것부터 지우고, 쓰고 있는 것은 지우지 않는다', () => {
    const used = figures.hold(0, worn(1), true);
    const rested = Array.from({ length: 40 }, (_, i) => figures.hold(i + 1, worn(1), true));
    rested.forEach((set) => figures.release(set));
    expect(rested.slice(0, 8).every((set) => set.destroyed)).toBe(true);
    expect(rested.slice(8).some((set) => set.destroyed)).toBe(false);
    expect(used.destroyed).toBe(false);
    expect(figures.size).toBe(33);
    // 지운 것을 다시 찾으면 새로 그린다.
    expect(figures.hold(1, worn(1), true)).not.toBe(rested[0]);
  });

  it('그리기도 전에 떠난 사람의 그림은 그리지 않고 버린다', () => {
    figures.hold(1, worn(1));
    figures.hold(2, worn(1));
    const late = figures.hold(3, worn(1));
    figures.release(late);
    expect(late.destroyed).toBe(true);
    figures.tick();
    expect(late.ready).toBe(false);
    expect(figures.size).toBe(2);
  });
});
