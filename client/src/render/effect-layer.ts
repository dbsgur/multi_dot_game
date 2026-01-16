import { type Container, Sprite } from 'pixi.js';
import type { Effect, EffectKind } from '../game/effects';
import type { Character, World } from '../game/world';
import { FX_FRAMES, fxName } from './sheet';
import type { SheetTextures } from './textures';
import { type Camera, TILE_PX } from './viewport';

/** 얼음은 앞 두 장으로 퍼지고, 세 번째 장으로 머물다 마지막 장으로 끝난다. */
const ICE_SPREAD_MS = 80;
const ICE_MELT_MS = 250;
/** 캐릭터를 따라다니는 이펙트를 몸 가운데에 맞추는 높이. */
const BODY_LIFT_PX = 10;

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
      if (now < effect.start || now >= effect.end) continue;
      const pool = effect.kind === 'ice' ? this.floor : this.air;
      const sprite = pool.take(frameOf(effect, now));
      sprite.rotation = effect.angle;
      place(sprite, effect, world!, camera, now);
    }
    this.floor.end();
    this.air.end();
  }
}

function frameOf(effect: Effect<Character>, now: number): string {
  const { kind, start, end } = effect;
  if (kind === 'spark') return fxName('hit', 0);
  if (kind === 'ice') {
    if (now >= end - ICE_MELT_MS) return fxName('ice', 3);
    return fxName('ice', Math.min(2, Math.floor((now - start) / ICE_SPREAD_MS)));
  }
  return fxName(kind, Math.floor(((now - start) / (end - start)) * FX_FRAMES[kind]));
}

const LIFT: Readonly<Partial<Record<EffectKind, number>>> = { heal: BODY_LIFT_PX, levelup: 0 };

function place(
  sprite: Sprite,
  { kind, owner, x, y, dx, dy, start, end }: Effect<Character>,
  world: World,
  camera: Camera,
  now: number,
): void {
  if (owner) {
    const pose = world.poseOf(owner, now);
    sprite.position.set(
      camera.footX(pose.x) / camera.zoom,
      camera.footY(pose.y) / camera.zoom - (LIFT[kind] ?? 0),
    );
    return;
  }
  const t = (now - start) / (end - start);
  sprite.position.set(
    Math.round((x + dx * t + 0.5) * TILE_PX),
    Math.round((y + dy * t + 0.5) * TILE_PX),
  );
}

class SpritePool {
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
