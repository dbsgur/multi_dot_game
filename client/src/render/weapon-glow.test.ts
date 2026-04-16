import { Container, Sprite, Texture } from 'pixi.js';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { GLOW_TINTS, HALO_STEPS, glowOf } from '../game/gear-glow';
import type { Person } from '../game/world';
import type { Pose } from './figure';
import type { FigureSet } from './figure-textures';
import { REACHES, RIM_REACH, type WeaponEdge } from './weapon-edges';
import { WeaponGlow } from './weapon-glow';

const motion = vi.hoisted(() => ({ reduced: false }));
vi.mock('./reduced-motion', () => ({ reducesMotion: () => motion.reduced }));

/** 무기가 보이는 자세와, 몸에 다 가려 보이지 않는 자세. */
const ARMED: Pose = 'down/0';
const HIDDEN: Pose = 'up/0';
const edge: WeaponEdge = {
  line: { anchorX: 0.5, anchorY: 1, whole: new Texture(), rows: [] },
  spots: [[-3, -10], [-2, -10], [4, -6]],
  spreads: new Map(REACHES.map((reach) => [reach, { texture: new Texture(), x: -8 - reach, y: -24 - reach }])),
};
const figure = { edge: (pose: Pose) => (pose === ARMED ? edge : null) } as unknown as FigureSet;

describe('강화한 무기의 빛', () => {
  let person: { kind: string; id: number; weaponPlus: number; dead: boolean };
  let among: Container;
  let body: Sprite;
  let glow: WeaponGlow;

  beforeEach(() => {
    motion.reduced = false;
    person = { kind: 'player', id: 3, weaponPlus: 0, dead: false };
    among = new Container({ sortableChildren: true });
    glow = new WeaponGlow(person as Person);
    body = new Sprite();
    among.addChild(glow.back, body, glow.front);
  });

  const draw = (now = 0, pose: Pose = ARMED, mirrored = false, drawn: FigureSet | null = figure) => {
    body.zIndex = 40;
    body.position.set(100, 50);
    glow.update({ figure: drawn, pose, mirrored, sprite: body }, now);
    among.sortChildren();
  };
  /** 몸 뒤에 깔린 빛들. 넓게 번지는 것과 검은 오라의 안쪽 빛. */
  const lights = () => (glow.back.children as Sprite[]).filter((sprite) => sprite.visible);
  /** 테두리의 색. 보이지 않으면 null. */
  const lineTint = () => {
    const [line] = glow.front.children as Container[];
    return glow.front.visible ? (line!.children[0] as Sprite).tint : null;
  };
  const sparks = () => (glow.front.children.slice(1) as Sprite[]).filter((sprite) => sprite.visible);

  it('강화하지 않았으면 아무것도 보이지 않는다', () => {
    draw();
    expect([glow.back.visible, glow.front.visible]).toEqual([false, false]);
  });

  it('+1부터 무기의 테두리가 강화 수치의 색으로 빛나고, 빛은 몸 뒤에 테두리는 몸 앞에 놓인다', () => {
    person.weaponPlus = 4;
    draw();
    expect(lineTint()).toBe(GLOW_TINTS.blue);
    expect(lights()).toEqual([]);
    expect(among.children).toEqual([glow.back, body, glow.front]);
    expect([glow.back.zIndex, glow.front.zIndex]).toEqual([40, 40]);
    expect([glow.front.x, glow.front.y]).toEqual([100, 50]);
    person.weaponPlus = 5;
    draw();
    expect(lineTint()).toBe(GLOW_TINTS.violet);
  });

  it('+100부터 빛이 번지고 불티가 떠오르며, 단계가 오르면 색과 넓이와 불티가 달라진다', () => {
    person.weaponPlus = 100;
    draw();
    const [first] = lights();
    expect(lights()).toHaveLength(1);
    expect(first).toMatchObject({ tint: GLOW_TINTS.gray, blendMode: 'add', x: -11, y: -27 });
    expect(sparks()).toHaveLength(glowOf(100)!.halo!.sparks);
    person.weaponPlus = 500;
    draw();
    expect(lights()[0]).toMatchObject({ tint: GLOW_TINTS.orange, x: -12, y: -28 });
    expect(sparks()).toHaveLength(glowOf(500)!.halo!.sparks);
  });

  it('검은 오라는 빛을 더하지 않고 덮으며, 무기에 붙은 안쪽만 빛난다. 끝에서는 금빛이다', () => {
    person.weaponPlus = 900;
    draw();
    const [dark, rim] = lights();
    expect(dark!.blendMode).toBe('normal');
    expect(rim).toMatchObject({ tint: GLOW_TINTS.violet, blendMode: 'add', x: -8 - RIM_REACH });
    person.weaponPlus = HALO_STEPS.at(-1)!;
    draw();
    expect(lights()[1]!.tint).toBe(GLOW_TINTS.gold);
    expect(sparks().every((spark) => spark.tint === GLOW_TINTS.gold)).toBe(true);
    // 다시 낮은 것을 들면 안쪽 빛과 남는 불티가 꺼진다.
    person.weaponPlus = 100;
    draw();
    expect(lights()).toHaveLength(1);
    expect(sparks()).toHaveLength(glowOf(100)!.halo!.sparks);
  });

  it('불티는 무기의 둘레에서 나서 위로 떠오른다', () => {
    person.weaponPlus = 300;
    for (const now of [0, 130, 460, 790, 1500]) {
      draw(now);
      for (const spark of sparks()) {
        const from = edge.spots.filter(([x, y]) => Math.abs(spark.x - x) <= 1 && spark.y <= y && spark.y >= y - 6);
        expect(from.length, `${now}ms에 (${spark.x}, ${spark.y})`).toBeGreaterThan(0);
        expect(spark.alpha).toBeGreaterThanOrEqual(0);
        expect(spark.alpha).toBeLessThanOrEqual(1);
      }
    }
  });

  it('오른쪽을 보면 함께 뒤집히고, 쓰러졌거나 무기가 보이지 않는 그림이면 꺼진다', () => {
    person.weaponPlus = 200;
    draw(0, ARMED, true);
    expect([glow.back.scale.x, glow.front.scale.x]).toEqual([-1, -1]);
    draw(0, HIDDEN);
    expect([glow.back.visible, glow.front.visible]).toEqual([false, false]);
    draw(0, ARMED, false, null);
    expect([glow.back.visible, glow.front.visible]).toEqual([false, false]);
    draw();
    person.dead = true;
    draw();
    expect([glow.back.visible, glow.front.visible]).toEqual([false, false]);
  });

  it('움직임을 줄이면 빛은 그대로 두고 불티만 뺀다', () => {
    motion.reduced = true;
    person.weaponPlus = 800;
    draw(0);
    const { alpha, tint } = lights()[0]!;
    draw(5000);
    expect(lights()[0]).toMatchObject({ alpha, tint });
    expect(sparks()).toEqual([]);
  });

  it('오라가 쓰는 넓이의 빛은 모두 만들어 둔다', () => {
    for (const plus of HALO_STEPS) expect(REACHES).toContain(glowOf(plus)!.halo!.reach);
  });
});
