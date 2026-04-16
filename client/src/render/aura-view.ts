import { type Container, Sprite, type Texture } from 'pixi.js';
import { type Aura, auraOf } from '../game/aura';
import type { Person } from '../game/world';
import type { AuraStrips } from './aura-strips';
import { BodyOutline } from './body-outline';
import type { FigureSet } from './figure-textures';
import type { Pose } from './figure';
import { reducesMotion } from './reduced-motion';

/** 한 장면이 보이는 시간. */
const BEAT_MS = 90;
/** 움직임을 줄였을 때 내내 보여 줄 장면. 불꽃이 가장 높고 번개는 거의 꺼진 때다. */
const STILL_BEAT = 7;

/** 지금 그린 몸. */
export interface DrawnBody {
  /** 몸에 쓴 그림과 그 자세. 쓰러져 혼불로 떠 있거나 아직 그리지 못했으면 null. */
  readonly figure: FigureSet | null;
  readonly pose: Pose;
  readonly mirrored: boolean;
  readonly sprite: Sprite;
}

/** 환생을 거듭한 사람의 테두리와 오라. */
export class AuraView {
  private readonly outline = new BodyOutline();
  private flame: Sprite | null = null;
  /** 마지막으로 받은 불꽃의 장면들과 그 크기. */
  private frames: readonly Texture[] | null = null;
  private size = 1;
  private aura: Aura | null = null;
  private rebirths = 0;

  /** `ground`는 모두의 발밑, `among`은 캐릭터들이 서는 층이다. */
  constructor(
    private readonly person: Person,
    private readonly strips: AuraStrips,
    private readonly ground: Container,
    among: Container,
  ) {
    among.addChild(this.outline.view);
  }

  /** `x`, `y`는 발의 그림 픽셀 좌표. */
  update({ figure, pose, mirrored, sprite }: DrawnBody, x: number, y: number, now: number): void {
    const { person, outline } = this;
    if (this.rebirths !== person.rebirths) this.recount(person.rebirths);
    const aura = person.dead || !figure ? null : this.aura;
    if (aura) this.kindle(aura);
    const frames = aura && this.frames;
    outline.view.visible = aura !== null;
    // 같은 높이면 먼저 넣은 것이 뒤에 놓이므로, 남의 몸에는 겹치고 내 몸은 가리지 않는다.
    // 안 보이는 동안에도 맞춰 둔다. 한 번이라도 어긋나면 앞뒤가 뒤집힌 채 남는다.
    outline.view.zIndex = sprite.zIndex;
    if (this.flame) this.flame.visible = frames !== null;
    if (!aura || !figure) return;
    // 모두 한 박자로 타오르지 않게 저마다 어긋나게 한다.
    const beat = reducesMotion() ? STILL_BEAT : Math.floor(now / BEAT_MS) + person.id * 5;
    outline.draw(figure.outline(pose), mirrored, aura.outline, beat);
    outline.view.position.copyFrom(sprite.position);
    if (!frames) return;
    if (!this.flame) this.flame = this.ground.addChild(new Sprite());
    const { flame } = this;
    flame.texture = frames[beat % frames.length]!;
    flame.anchor.copyFrom(flame.texture.defaultAnchor!);
    flame.position.set(x, y);
    // 큰 오라가 옆 사람의 작은 오라를 덮지 않게 큰 것부터 깐다.
    flame.zIndex = y - this.size * 1e6;
  }

  destroy(): void {
    this.outline.view.destroy({ children: true });
    this.flame?.destroy();
  }

  /** 새 그림을 받는 동안에는 앞서 타오르던 불꽃을 그대로 둔다. */
  private kindle(aura: Aura): void {
    const frames = this.strips.frames(aura);
    if (!frames) return;
    this.frames = frames;
    this.size = aura.size;
  }

  private recount(rebirths: number): void {
    this.rebirths = rebirths;
    this.aura = auraOf(rebirths);
    // 환생하는 순간 바로 바뀌도록 내 다음 오라는 미리 받아 둔다.
    const next = this.person.kind === 'self' ? auraOf(rebirths + 1) : null;
    if (next) this.strips.frames(next);
  }
}
