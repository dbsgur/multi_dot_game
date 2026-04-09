import { describe, expect, it } from 'vitest';
import { Dir } from '../net/protocol';
import { SKILLS, WEAPONS, isUltimate } from './data';
import { type Effect, Effects } from './effects';
import { FX, frameAt } from './fx';
import type { Pose } from './motion';
import { SHOWS, Stage } from './skill-show';
import { ULTIMATES } from './ultimates';

const NOW = 1000;
const from: Pose = { x: 100, y: 100, dir: Dir.Down, frame: 0, walking: false };
const WIDE = { x: 32, y: 16 };
const PHONE = { x: 6, y: 12 };
const ultimates = [...SKILLS.values()].filter(isUltimate);
const melee = ultimates.filter(({ shape, lasts_ms }) => shape === 'screen' && !lasts_ms);
/** 그림 한 장이 덮는 넓이를 다 재지 않고, 가운데에서 이만큼은 칠한다고 본다. */
const PAINTS = 5;

interface Shown {
  effects: Effects<string>;
  stage: Stage<string>;
  landsIn: number;
}

function show(key: string, { view = WIDE, faint = false, calm = false } = {}): Shown {
  const skill = ultimates.find((one) => one.key === key)!;
  const effects = new Effects<string>();
  effects.view = { ...view, calm };
  const at = { x: from.x + skill.range, y: from.y };
  const stage = new Stage(effects, skill, '나', from, at, NOW, faint);
  return { effects, stage, landsIn: SHOWS[key]!.cast?.(stage) ?? 0 };
}

/** 보이는 동안 지나간 자리까지 세어, 그 칸의 둘레에 그림이 있었는지. */
function isPainted(list: readonly Effect<string>[], dx: number, dy: number): boolean {
  return list.some((effect) =>
    [0, 0.25, 0.5, 0.75, 1].some((t) => {
      const x = effect.x + effect.dx * t - from.x;
      const y = effect.y + effect.dy * t - from.y;
      return Math.abs(x - dx) <= PAINTS && Math.abs(y - dy) <= PAINTS;
    }),
  );
}

describe('필살기의 그림', () => {
  it('무기 아홉의 필살기가 모두 있다', () => {
    expect(Object.keys(ULTIMATES).sort()).toEqual(ultimates.map(({ key }) => key).sort());
    expect(ultimates.map(({ weapon }) => weapon)).toEqual(WEAPONS.map(({ id }) => id));
  });

  it.each([['넓은 화면', WIDE], ['전화기', PHONE]])('근접 필살기는 %s의 네 구석까지 닿는다', (_, view) => {
    for (const { key } of melee) {
      const { list } = show(key, { view }).effects;
      const corners = [[-1, -1], [1, -1], [-1, 1], [1, 1]].map(([x, y]) => [x! * view.x, y! * view.y]);
      const painted = corners.filter(([dx, dy]) => isPainted(list, dx!, dy!));
      // 한 줄로 베는 카타나와 갈래로 갈라지는 큰 방패는 화면의 끝에서 끝까지 이어지기만 한다.
      if (key === 'katana_ultimate' || key === 'great_ultimate') {
        const spans = list.map(({ x, y }) => Math.max(Math.abs(x - from.x) / view.x, Math.abs(y - from.y) / view.y));
        expect(Math.max(...spans), key).toBeGreaterThanOrEqual(1);
      } else expect(painted, key).toHaveLength(4);
    }
  });

  it('가장 넓은 화면에서도 한 번에 그리는 그림이 정해진 수를 넘지 않는다', () => {
    for (const { key } of ultimates) {
      const { list } = show(key).effects;
      // 넘치면 먼저 놓은 것이 밀려나 한쪽이 빈다. 몬스터마다 뜨는 맞은 그림의 자리도 남긴다.
      expect(list.length, key).toBeLessThanOrEqual(160);
    }
  });

  it('1초 반 안에 모두 끝난다', () => {
    for (const { key } of ultimates) {
      const { list, stirs } = show(key).effects;
      for (const { end } of [...list, ...stirs]) expect(end - NOW, key).toBeLessThanOrEqual(1500);
    }
  });

  it('내 것은 화면을 흔들고 어둡게 하지만, 남의 것은 그 사람 둘레에 옅게만 그린다', () => {
    for (const { key, shape, lasts_ms } of ultimates) {
      const mine = show(key).effects;
      const theirs = show(key, { faint: true }).effects;
      // 비가 내리는 동안의 어둠은 비를 그리는 쪽이 맡는다.
      expect(mine.stirs, key).toHaveLength(lasts_ms ? 0 : 1);
      expect(theirs.stirs, key).toEqual([]);
      expect(theirs.list.every(({ faint }) => faint), key).toBe(true);
      expect(theirs.list.length, key).toBeLessThanOrEqual(60);
      if (shape !== 'screen') continue;
      for (const { x } of theirs.list) expect(Math.abs(x - from.x), key).toBeLessThanOrEqual(16);
    }
  });

  it('번쩍임을 줄여 달라고 했으면 칼자국을 덜 그린다', () => {
    const count = (calm: boolean) => show('twin_ultimate', { calm }).effects.list.length;
    expect(count(true)).toBeLessThan(count(false) / 2);
  });

  it('어디에 있는 몬스터든 그림이 닿는 동안 맞은 것으로 보인다', () => {
    for (const { key, shape, size } of ultimates) {
      const { effects, stage, landsIn } = show(key);
      const [halfX, halfY] = shape === 'screen' ? [WIDE.x, WIDE.y] : [size, size];
      const last = Math.max(...effects.list.map(({ end }) => end), NOW);
      for (let dx = -halfX; dx <= halfX; dx += 4) {
        for (let dy = -halfY; dy <= halfY; dy += 4) {
          const lands = landsIn + (ULTIMATES[key]!.lands?.(stage, dx, dy) ?? 0);
          expect(lands, key).toBeGreaterThanOrEqual(0);
          expect(NOW + lands, key).toBeLessThanOrEqual(last);
        }
      }
    }
  });

  it('천수관음은 내 자리에 손바닥 하나만 놓고, 그 손이 땅을 치는 장에 화면을 흔들며 맞힌다', () => {
    for (const faint of [false, true]) {
      const { list } = show('beads_ultimate', { faint }).effects;
      expect(list).toMatchObject([{ kind: 'palm', x: from.x, y: from.y, turn: 0, start: NOW, faint }]);
    }
    const { effects, stage } = show('beads_ultimate');
    const strikes = FX.palm.ms / FX.palm.frames;
    expect(frameAt('palm', strikes, FX.palm.ms)).toBe(1);
    expect(effects.stirs[0]!.shakeAt).toBe(NOW + strikes);
    expect(ULTIMATES.beads_ultimate!.lands!(stage, 8, -8)).toBe(strikes);
  });

  it('언월도의 검기와 기마병은 가까운 몬스터에 먼저 닿는다', () => {
    const at = (key: string, dx: number) => ULTIMATES[key]!.lands!(show(key).stage, dx, 0);
    expect(at('glaive_ultimate', 3)).toBeLessThan(at('glaive_ultimate', 20));
    expect(at('glaive_ultimate', -20)).toBe(at('glaive_ultimate', 20));
    // 기마병은 왼쪽에서 오른쪽으로 달린다.
    expect(at('guard_ultimate', -20)).toBeLessThan(at('guard_ultimate', 20));
  });
});
