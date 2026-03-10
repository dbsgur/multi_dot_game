import { type Container, Sprite } from 'pixi.js';
import type { Effect } from '../game/effects';
import { FX, type FxArt, type FxKind, frameAt } from '../game/fx';
import type { Character, World } from '../game/world';
import { fxName } from './sheet';
import type { SheetTextures } from './textures';
import { type Camera, TILE_PX } from './viewport';

/** 캐릭터를 따라다니는 이펙트를 몸 가운데에 맞추는 높이. */
const BODY_LIFT_PX = 10;
/** 나와 상관없는 싸움은 이만큼 옅게 그린다. */
const FAINT_ALPHA = 0.55;

/** 잠깐 보이는 이펙트들. 스프라이트는 만들어 둔 것을 돌려 쓴다. */
export class EffectLayer {
  private readonly floor: SpritePool;
  private readonly air: SpritePool;

  /** `floor`는 캐릭터의 발밑, `air`는 캐릭터의 앞. */
  constructor(textures: SheetTextures, floor: Container, air: Container) {
    this.floor = new SpritePool(textures, floor);
    this.air = new SpritePool(textures, air);
  }

  draw(world: World | null, camera: Camera, now: number): void {
    this.floor.begin();
    this.air.begin();
    for (const effect of world?.effects.list ?? []) {
      const { kind, start, end } = effect;
      if (now < start || now >= end) continue;
      const pool = artOf(kind).floor ? this.floor : this.air;
      const sprite = pool.take(fxName(kind, frameAt(kind, now - start, end - start)));
      sprite.rotation = effect.turn;
      sprite.scale.set(effect.flipX ? -1 : 1, effect.flipY ? -1 : 1);
      sprite.alpha = effect.faint ? FAINT_ALPHA : 1;
      place(sprite, effect, world!, camera, now);
    }
    this.floor.end();
    this.air.end();
  }
}

function artOf(kind: FxKind): FxArt {
  return FX[kind];
}

function place(
  sprite: Sprite,
  { kind, owner, x, y, dx, dy, start, end }: Effect<Character>,
  world: World,
  camera: Camera,
  now: number,
): void {
  const { stands } = artOf(kind);
  if (owner) {
    const pose = world.poseOf(owner, now);
    sprite.position.set(
      camera.footX(pose.x) / camera.zoom,
      camera.footY(pose.y) / camera.zoom - (stands ? 0 : BODY_LIFT_PX),
    );
    return;
  }
  const t = (now - start) / (end - start);
  sprite.position.set(
    Math.round((x + dx * t + 0.5) * TILE_PX),
    Math.round((y + dy * t + (stands ? 1 : 0.5)) * TILE_PX),
  );
}

/** 만들어 둔 스프라이트를 프레임마다 돌려 쓴다. */
export class SpritePool {
  private readonly sprites: Sprite[] = [];
  private used = 0;

  constructor(
    private readonly textures: SheetTextures,
    private readonly parent: Container,
  ) {}

  begin(): void {
    this.used = 0;
  }

  take(name: string): Sprite {
    let sprite = this.sprites[this.used];
    if (!sprite) {
      sprite = new Sprite();
      this.sprites.push(sprite);
      this.parent.addChild(sprite);
    }
    this.used += 1;
    sprite.visible = true;
    this.textures.apply(sprite, name);
    return sprite;
  }

  end(): void {
    for (let i = this.used; i < this.sprites.length; i++) this.sprites[i]!.visible = false;
  }
}
