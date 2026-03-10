import { Container, Graphics } from 'pixi.js';
import { FX, frameAt } from '../game/fx';
import { noise } from '../game/noise';
import { rainersNear } from '../game/rain';
import type { Player, World } from '../game/world';
import { Fade } from './cover';
import { SpritePool } from './effect-layer';
import { reducesMotion } from './reduced-motion';
import { RAIN, fxName } from './sheet';
import type { SheetTextures } from './textures';
import { type Camera, TILE_PX } from './viewport';

/** 무늬 한 장의 크기. 이만큼 밀면 처음과 똑같아진다. */
const PATTERN = { w: 96, h: 128 };
/** 1초에 떨어지는 거리. 그림 픽셀. */
const FALL = { near: 800, far: 500 };
/** 빗줄기는 세 칸 떨어질 때 왼쪽으로 한 칸 간다. */
const SLANT = 1 / 3;
const CALM_SPEED = 0.35;
const FADE_MS = 320;

/** 남의 비가 내리는 둘레. 칸. */
const NEARBY = { x: 6, y: 4.5 };
const NEARBY_ALPHA = 0.6;

/** 물방울 하나가 튀고 다음 자리에서 다시 튈 때까지의 시간. */
const SPLASH_EVERY_MS = 620;
/** 물방울 하나가 맡는 땅의 한 변. 그림 픽셀. */
const SPLASH_PX = 52;

interface Area {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** 독의 비. 내 것은 화면 전체에, 남의 것은 그 사람 둘레에만 내린다. */
export class RainLayer {
  /** 캐릭터의 뒤와 앞. 굵은 비만 앞에 있어 캐릭터가 묻히지 않는다. */
  readonly behind = new Container();
  readonly front = new Container();
  private readonly far: SpritePool;
  private readonly near: SpritePool;
  private readonly splashes: SpritePool;
  private readonly mine = new Fade(FADE_MS);
  private readonly showers = new Map<Player, Shower>();

  /** `floor`는 캐릭터의 발밑. */
  constructor(private readonly textures: SheetTextures, floor: Container) {
    this.far = new SpritePool(textures, this.behind);
    this.near = new SpritePool(textures, this.front);
    this.splashes = new SpritePool(textures, floor);
  }

  /** 내 비가 내리는 정도(0~1). */
  get strength(): number {
    return this.mine.value;
  }

  draw(world: World | null, camera: Camera, now: number): void {
    const self = world?.self;
    this.mine.toward(!!self && !self.dead && self.statuses.has('rain', now), now);
    for (const pool of [this.far, this.near, this.splashes]) pool.begin();
    if (this.mine.value > 0) {
      const { left, top, right, bottom } = camera.visibleTiles();
      const screen = {
        left: left * TILE_PX, top: top * TILE_PX, right: (right + 1) * TILE_PX, bottom: (bottom + 1) * TILE_PX,
      };
      this.behind.alpha = this.mine.value;
      this.front.alpha = this.mine.value;
      pour(this.far, RAIN.far, FALL.far, screen, now);
      pour(this.near, RAIN.near, FALL.near, screen, now);
      splash(this.splashes, screen, this.mine.value, now);
    }
    this.drawOthers(world, now);
    for (const pool of [this.far, this.near, this.splashes]) pool.end();
  }

  private drawOthers(world: World | null, now: number): void {
    const near = world?.self ? rainersNear(world, now) : [];
    for (const player of near) {
      if (this.showers.has(player)) continue;
      const shower = new Shower(this.textures);
      this.showers.set(player, shower);
      this.front.parent!.addChildAt(shower.view, this.front.parent!.getChildIndex(this.front));
    }
    for (const [player, shower] of this.showers) {
      const strength = shower.update(near.includes(player), now);
      if (strength === 0) {
        shower.destroy();
        this.showers.delete(player);
        continue;
      }
      const { x, y } = player.motion.sample(now);
      const [middleX, middleY] = [(x + 0.5) * TILE_PX, (y + 0.5) * TILE_PX];
      const [halfX, halfY] = [NEARBY.x * TILE_PX, NEARBY.y * TILE_PX];
      const area = {
        left: middleX - halfX, top: middleY - halfY, right: middleX + halfX, bottom: middleY + halfY,
      };
      shower.pour(area, middleX, middleY, now);
      splash(this.splashes, shrunk(area), strength * NEARBY_ALPHA, now);
    }
  }
}

/** 남의 비 한 줄기. 둥근 테두리 밖으로는 내리지 않는다. */
class Shower {
  readonly view = new Container();
  private readonly drops = new Container();
  private readonly edge = new Graphics().ellipse(0, 0, NEARBY.x * TILE_PX, NEARBY.y * TILE_PX).fill(0xffffff);
  private readonly pool: SpritePool;
  private readonly fade = new Fade(FADE_MS);
  private isNew = true;

  constructor(textures: SheetTextures) {
    this.pool = new SpritePool(textures, this.drops);
    this.view.addChild(this.drops, this.edge);
    this.drops.mask = this.edge;
  }

  /** 내리는 정도(0~1). 0이면 그쳤다. */
  update(on: boolean, now: number): number {
    // 처음에는 서서히 나타나게 한 번 0에 둔다.
    if (this.isNew) this.fade.toward(false, now - 1);
    this.isNew = false;
    this.fade.toward(on, now);
    this.view.alpha = this.fade.value * NEARBY_ALPHA;
    return this.fade.value;
  }

  pour(area: Area, x: number, y: number, now: number): void {
    this.edge.position.set(Math.round(x), Math.round(y));
    this.pool.begin();
    pour(this.pool, RAIN.near, FALL.near, area, now);
    this.pool.end();
  }

  destroy(): void {
    this.view.destroy({ children: true });
  }
}

/** 둥근 테두리의 바깥에는 물방울이 튀지 않게 줄인다. */
function shrunk({ left, top, right, bottom }: Area): Area {
  const [dx, dy] = [(right - left) / 7, (bottom - top) / 7];
  return { left: left + dx, top: top + dy, right: right - dx, bottom: bottom - dy };
}

/** `area`를 무늬로 덮는다. 땅에 붙어 내리므로 걸어도 비가 함께 끌려오지 않는다. */
function pour(pool: SpritePool, name: string, fall: number, { left, top, right, bottom }: Area, now: number): void {
  const fallen = (now / 1000) * fall * (reducesMotion() ? CALM_SPEED : 1);
  const startX = wrapDown(left, -fallen * SLANT, PATTERN.w);
  const startY = wrapDown(top, fallen, PATTERN.h);
  for (let y = startY; y < bottom; y += PATTERN.h) {
    for (let x = startX; x < right; x += PATTERN.w) pool.take(name).position.set(x, y);
  }
}

/** `edge`보다 크지 않으면서, `shift`만큼 민 무늬의 이음새가 놓이는 가장 가까운 자리. */
function wrapDown(edge: number, shift: number, size: number): number {
  const phase = Math.round(shift) % size;
  return Math.floor((edge - phase) / size) * size + phase;
}

/** 땅 여기저기에서 튀는 물방울. 땅을 나눈 네모마다 하나씩이라 걸어도 함께 끌려오지 않는다. */
function splash(pool: SpritePool, { left, top, right, bottom }: Area, alpha: number, now: number): void {
  const { ms } = FX.venom_splash;
  for (let row = Math.floor(top / SPLASH_PX); row * SPLASH_PX < bottom; row++) {
    for (let column = Math.floor(left / SPLASH_PX); column * SPLASH_PX < right; column++) {
      const seed = row * 4096 + column;
      const clock = now + noise(seed) * SPLASH_EVERY_MS;
      const turn = Math.floor(clock / SPLASH_EVERY_MS);
      const age = clock - turn * SPLASH_EVERY_MS;
      if (age >= ms) continue;
      const sprite = pool.take(fxName('venom_splash', frameAt('venom_splash', age, ms)));
      sprite.alpha = alpha;
      sprite.position.set(
        Math.round((column + noise(seed, turn + 1)) * SPLASH_PX),
        Math.round((row + noise(seed, -turn - 1)) * SPLASH_PX),
      );
    }
  }
}
