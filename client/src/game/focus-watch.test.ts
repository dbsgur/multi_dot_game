import { describe, expect, it } from 'vitest';
import { FocusBand } from '../net/protocol';
import { bandOf } from './focus';
import { FocusWatch } from './focus-watch';
import { ME, Weapon, focus, holding, receive, spare, stats, weaponItem, welcome, worldWith } from './testing';

const { Orb, Glaive } = Weapon;
const hold = (kind: number) => ({ type: 'Weapon', id: ME, item: weaponItem(kind) }) as const;

/** 오브로 이어 가다 언월도로 바꿔 경고를 띄운 때. */
function warned(level = 7) {
  const world = worldWith(Orb, stats({ level }), focus(bandOf(Orb)));
  const watch = new FocusWatch();
  watch.update(world);
  receive(world, 2000, hold(Glaive));
  expect(watch.update(world)).toMatchObject({ type: 'break' });
  return { world, watch };
}

describe('싸움을 멈추고 알릴 때', () => {
  it('5, 10, 20레벨이 된 순간에만 알리고 접속할 때는 알리지 않는다', () => {
    const world = worldWith(Orb, stats({ level: 4 }));
    const watch = new FocusWatch();
    const at = (level: number) => {
      receive(world, 2000, stats({ level }));
      return watch.update(world);
    };
    expect(at(4)).toBeNull();
    const told = [5, 6, 9, 10, 11, 20, 21, 30].filter((level) => at(level)?.type === 'start');
    expect(told).toEqual([5, 10, 20]);
    receive(world, 9000, welcome(), stats({ level: 10 }), holding(Orb));
    expect(watch.update(world)).toBeNull();
  });

  it('이어 가는 중에 다른 종류로 바꾸면 알리고, 같은 종류나 이미 깨진 때는 알리지 않는다', () => {
    const swapped = (band: number, item: number) => {
      const world = worldWith(Orb, stats({ level: 7 }), focus(band));
      const watch = new FocusWatch();
      watch.update(world);
      receive(world, 2000, { type: 'Weapon', id: ME, item });
      return watch.update(world)?.type === 'break';
    };
    const glaive = weaponItem(Glaive);
    expect(swapped(bandOf(Orb), glaive)).toBe(true);
    expect(swapped(bandOf(Orb), weaponItem(Orb) + 1)).toBe(false);
    expect(swapped(FocusBand.Broken, glaive)).toBe(false);
    expect(swapped(FocusBand.None, glaive)).toBe(false);
  });

  it('바꾸기를 누른 순간에도 같은 말을 미리 알 수 있다', () => {
    const world = worldWith(Orb, stats({ level: 7 }), focus(bandOf(Orb)), holding(Orb, spare(Glaive)));
    const watch = new FocusWatch();
    watch.update(world);
    const early = watch.beforeSwap(world);
    expect(early).toMatchObject({ type: 'break', text: expect.stringContaining('언월도로 싸우면') });
    // 답이 오기 전에 다른 소식이 와도 미리 띄운 말을 거두지 않는다.
    expect(watch.update(world)).toBeNull();
    receive(world, 2000, { type: 'Weapon', id: ME, item: weaponItem(Glaive) });
    expect(watch.update(world)).toEqual(early);
  });

  it('싸우지 않고 원래 무기로 되돌리면 경고를 거두고, 다시 바꾸면 또 알린다', () => {
    const { world, watch } = warned();
    expect(watch.update(world)).toBeNull();
    receive(world, 4000, hold(Orb));
    expect(watch.update(world)).toEqual({ type: 'clear' });
    expect(watch.update(world)).toBeNull();
    receive(world, 6000, hold(Glaive));
    expect(watch.update(world)).toMatchObject({ type: 'break' });
  });

  it('싸워서 끝나면 경고 대신 끝났다고 한 번 알린다', () => {
    const { world, watch } = warned();
    receive(world, 3000, focus(FocusBand.Broken));
    expect(watch.update(world)).toEqual({
      type: 'broken', text: '오브 전념이 끝났습니다. 10레벨까지는 어떤 무기로 싸워도 됩니다',
    });
    expect(watch.update(world)).toBeNull();
  });

  it('바꿔 든 채 30레벨이 되면 잃을 것이 없으므로 경고를 거둔다', () => {
    const { world, watch } = warned(29);
    receive(world, 3000, stats({ level: 30 }), focus(FocusBand.None, { [Orb]: 1 }));
    expect(watch.update(world)).toEqual({ type: 'clear' });
  });
});
