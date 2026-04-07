import { Container, Sprite, Texture } from 'pixi.js';
import { type EdgeColor, GLOW_TINTS, type GearGlow, HALO_STEPS, type Halo, glowOf } from '../game/gear-glow';
import type { Person } from '../game/world';
import type { DrawnBody } from './aura-view';
import { BodyOutline } from './body-outline';
import { outlineTint } from './outline-shape';
import { reducesMotion } from './reduced-motion';
import { WHITE, blend } from './tint';
import { type EdgeTextures, RIM_REACH, type Spread, type WeaponEdge } from './weapon-edges';

/** 테두리의 무지개가 한 칸 흐르는 시간. 환생의 테두리와 같다. */
const BEAT_MS = 90;
/** 움직임을 줄였을 때 내내 보여 줄 장면과 밝기. */
const STILL_BEAT = 7;
const STILL_LIGHT = 0.8;
/** 빛이 한 번 밝아졌다 어두워지는 시간. */
const PULSE_MS = 1900;
/** 불티 하나가 떠올라 사라지는 시간과 높이. */
const SPARK_MS = 800;
const SPARK_RISE = 6;
/** 검은 오라는 빛을 더하지 않고 덮는다. 무기에 붙은 안쪽과 불티만 빛난다. */
const BLACK = 0x0d0718;
const BLACK_LIGHT = GLOW_TINTS.violet;
/** 가장 높은 단계의 안쪽 빛과 불티. */
const LAST_LIGHT = GLOW_TINTS.gold;
const RAINBOW_HEIGHT = 12;

/**
 * 강화한 무기의 테두리와 오라. 테두리와 불티는 몸 그림 위에, 무기가 보이는 자리에 겹친다.
 * 번지는 빛은 몸 뒤에 깔아 얼굴과 옷을 덮지 않는다.
 */
export class WeaponGlow {
  /** 캐릭터들이 서는 층에 몸보다 먼저 넣는다. */
  readonly back = new Container();
  /** 같은 층에 몸보다 나중에 넣는다. */
  readonly front = new Container();
  private readonly line: BodyOutline;
  private readonly spread = new Sprite();
  /** 검은 오라의 안쪽 빛. */
  private readonly rim = new Sprite();
  private readonly sparks: Sprite[] = [];
  private plus = 0;
  private glow: GearGlow | null = null;

  constructor(
    private readonly person: Person,
    private readonly edges: EdgeTextures,
  ) {
    this.line = new BodyOutline(edges);
    this.back.addChild(this.spread, this.rim);
    this.rim.blendMode = 'add';
    this.front.addChild(this.line.view);
    this.back.visible = this.front.visible = false;
  }

  update({ name, mirrored, sprite }: DrawnBody, now: number): void {
    const { person } = this;
    if (this.plus !== person.weaponPlus) {
      this.plus = person.weaponPlus;
      this.glow = glowOf(this.plus);
    }
    const { glow } = this;
    const edge = glow && !person.dead ? this.edges.find(name) : null;
    for (const view of [this.back, this.front]) {
      view.visible = edge !== null;
      // 같은 높이면 넣은 차례대로 놓인다. 안 보이는 동안에도 맞춰 두어 앞뒤가 뒤집히지 않게 한다.
      view.zIndex = sprite.zIndex;
      view.position.copyFrom(sprite.position);
      view.scale.x = mirrored ? -1 : 1;
    }
    if (!edge || !glow) return;
    const still = reducesMotion();
    // 모두 한 박자로 빛나지 않게 저마다 어긋나게 한다.
    const beat = still ? STILL_BEAT : Math.floor(now / BEAT_MS) + person.id * 5;
    this.line.draw(name, false, tintOf(glow.edge), beat);
    this.light(edge, glow.halo, beat, still ? null : now);
  }

  destroy(): void {
    this.back.destroy({ children: true });
    this.front.destroy({ children: true });
  }

  /** `now`가 null이면 멈춘 그림이다. 불티는 보이지 않는다. */
  private light(edge: WeaponEdge, halo: Halo | null, beat: number, now: number | null): void {
    const { spread, rim, sparks, person } = this;
    const lit = halo && edge.spreads.get(halo.reach);
    const black = halo?.color === 'black';
    spread.visible = Boolean(lit);
    rim.visible = Boolean(lit) && black;
    const count = halo && lit && now !== null && edge.spots.length > 0 ? halo.sparks : 0;
    while (sparks.length < count) sparks.push(this.front.addChild(new Sprite(Texture.WHITE)));
    sparks.forEach((spark, i) => (spark.visible = i < count));
    if (!halo || !lit) return;
    const wave = now === null ? STILL_LIGHT : 0.7 + 0.3 * Math.sin((now / PULSE_MS + person.id * 0.37) * Math.PI * 2);
    place(spread, lit);
    spread.blendMode = black ? 'normal' : 'add';
    spread.tint = haloTint(halo, beat);
    spread.alpha = black ? 1 : wave;
    if (black) {
      place(rim, edge.spreads.get(RIM_REACH)!);
      rim.tint = sparkTint(halo, beat);
      rim.alpha = wave;
    }
    for (let i = 0; i < count; i++) {
      // 불티마다 떠오르는 때가 다르다. 한 번 떠오를 때마다 다른 칸에서 난다.
      const age = (now ?? 0) / SPARK_MS + i / count + person.id * 0.61;
      const [turn, t] = [Math.floor(age), age % 1];
      const pick = scramble(turn * 31 + i * 17 + person.id);
      const [x, y] = edge.spots[pick % edge.spots.length]!;
      const spark = sparks[i]!;
      spark.setSize(1, 1);
      spark.position.set(x + Math.round((((pick >>> 8) % 3) - 1) * t), y - Math.round(SPARK_RISE * t));
      spark.alpha = Math.min(1, t / 0.15, (1 - t) / 0.5);
      spark.tint = sparkTint(halo, beat + i * 9);
    }
  }
}

function tintOf(edge: EdgeColor): number | 'rainbow' {
  return edge === 'rainbow' ? 'rainbow' : GLOW_TINTS[edge];
}

function haloTint({ color }: Halo, beat: number): number {
  if (color === 'black') return BLACK;
  return color === 'rainbow' ? outlineTint('rainbow', RAINBOW_HEIGHT, beat) : GLOW_TINTS[color];
}

function sparkTint(halo: Halo, beat: number): number {
  if (halo.color !== 'black') return blend(haloTint(halo, beat), WHITE, 0.35);
  // 검은 오라가 한 번 더 깊어진 끝에서는 금빛이다.
  return halo.step === HALO_STEPS.length ? LAST_LIGHT : BLACK_LIGHT;
}

function place(sprite: Sprite, { texture, x, y }: Spread): void {
  sprite.texture = texture;
  sprite.position.set(x, y);
}

/** 이어지는 수가 비슷한 값을 갖지 않게 섞는다. */
function scramble(value: number): number {
  let hash = Math.imul(value, 0x27d4eb2d);
  hash = Math.imul(hash ^ (hash >>> 15), 0x85ebca6b);
  return (hash ^ (hash >>> 13)) >>> 0;
}
