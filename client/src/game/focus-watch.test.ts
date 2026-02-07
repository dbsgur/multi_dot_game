import { describe, expect, it } from 'vitest';
import { FocusBand } from '../net/protocol';
import { FocusWatch } from './focus-watch';
import { ME, Weapon, focus, holding, receive, spare, stats, weaponItem, welcome, worldWith } from './testing';

const { Orb, Glaive } = Weapon;

describe('싸움을 멈추고 알릴 때', () => {
  it('5, 10, 20레벨이 된 순간에만 알리고 접속할 때는 알리지 않는다', () => {
    const world = worldWith(Orb, stats({ level: 4 }));
    const watch = new FocusWatch();
    const at = (level: number) => {
      receive(world, 2000, stats({ level }));
      return watch.update(world);
    };
    expect(at(4)).toBeNull();
    const told = [5, 6, 9, 10, 11, 20, 21, 30].filter((level) => at(level) !== null);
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
      return watch.update(world) !== null;
    };
    const glaive = weaponItem(Glaive);
    expect(swapped(Orb, glaive)).toBe(true);
    expect(swapped(Orb, weaponItem(Orb) + 1)).toBe(false);
    expect(swapped(FocusBand.Broken, glaive)).toBe(false);
    expect(swapped(FocusBand.None, glaive)).toBe(false);
  });

  it('바꾸기를 누른 순간에도 같은 말을 미리 알 수 있다', () => {
    const world = worldWith(Orb, stats({ level: 7 }), focus(Orb), holding(Orb, spare(Glaive)));
    const watch = new FocusWatch();
    watch.update(world);
    const early = watch.beforeSwap(world);
    expect(early).toContain('언월도로 싸우면');
    receive(world, 2000, { type: 'Weapon', id: ME, item: weaponItem(Glaive) });
    expect(watch.update(world)).toBe(early);
  });
});
