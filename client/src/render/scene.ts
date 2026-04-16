import { Container, Graphics, type Renderer, type Sprite, autoDetectRenderer } from 'pixi.js';
import { SKILLS } from '../game/data';
import { threatOf } from '../game/foes';
import type { WorldMap } from '../game/map';
import type { View } from '../game/effects';
import { type Pose, STEP_MS } from '../game/motion';
import { duskOf, shakeOf } from '../game/stir';
import { type Character, FALL_MS, type Monster, type Person, World } from '../game/world';
import { TOWN_CENTER } from '../game/zones';
import { Dir, HitKind, StatusKind } from '../net/protocol';
import { Actor, type Layers, type PersonArt } from './actor';
import { AuraStrips } from './aura-strips';
import { overlaps } from './cover';
import { EffectLayer } from './effect-layer';
import { FigureTextures } from './figure-textures';
import { FloatingTexts } from './floating-texts';
import { isFighting, showsMyName } from './my-name';
import { RainLayer } from './rain-layer';
import { reducesMotion } from './reduced-motion';
import { type Sheet, TARGET } from './sheet';
import { Signs } from './signs';
import { SlamMarks } from './slam-marks';
import { Terrain } from './terrain';
import { SheetTextures } from './textures';
import { WHITE, blend, multiply } from './tint';
import { Camera, TILE_PX } from './viewport';
import { ZoneLight } from './zone-light';

const BACKGROUND = 0x1d1a26;
const ALLY_TINT = 0x92cfad;
const REACH_COLOR = 0xf9e294;
/** 필살기를 쓰는 동안 땅에 곱하는 색. */
const DUSK = 0x7e7898;
/** 비는 오래 내리므로 덜 어둡게 한다. */
const RAIN_DUSK = 0.55;
const HEALING_TOUCH = [...SKILLS.values()].find(({ key }) => key === 'beads_touch')!.id;

/** 싸움에 관해 화면에 더 그릴 것. */
export interface Marks {
  /** 때릴 몬스터. */
  readonly target: Monster | null;
  /** 치유하려고 고른 사람. */
  readonly ally: Person | null;
  /** 이 거리까지의 칸을 두른다. */
  readonly reach?: number | null;
}

const NO_MARKS: Marks = { target: null, ally: null };

/** 게임 화면. 상태를 갖지 않고 `World`를 매 프레임 그대로 옮겨 그린다. */
export class Scene {
  private readonly stage = new Container();
  /** 그림 픽셀 단위. 정수 배율로 확대된다. */
  private readonly field = new Container();
  /** CSS 픽셀 단위. 글자는 확대하지 않는다. */
  private readonly overlay = new Container();
  private readonly layers: Layers;
  private readonly textures: SheetTextures;
  private readonly personArt: PersonArt;
  private readonly terrain: Terrain;
  private readonly light = new ZoneLight();
  private readonly effects: EffectLayer;
  private readonly rain: RainLayer;
  private readonly texts: FloatingTexts;
  private readonly targetMark: Sprite;
  private readonly allyMark: Sprite;
  private readonly reachMark = new Graphics();
  private shownReach = 0;
  private readonly slams = new SlamMarks();
  private readonly signs: Signs;
  private readonly camera = new Camera();
  /** 번호는 다시 쓰이므로 캐릭터 자체를 열쇠로 쓴다. */
  private readonly actors = new Map<Character, Actor>();
  private frame = 0;
  private pixelRatio = 0;

  static async create(canvas: HTMLCanvasElement, map: WorldMap, sheet: Sheet): Promise<Scene> {
    const renderer = await autoDetectRenderer({
      canvas,
      preference: ['webgl', 'webgpu'],
      background: BACKGROUND,
      resolution: 1,
      // 입력과 접근성은 DOM으로 처리하므로 Pixi의 이벤트·접근성·필터 묶음을 받지 않는다.
      skipExtensionImports: true,
    });
    const scene = new Scene(renderer, canvas, map, sheet);
    scene.warmUp(map);
    return scene;
  }

  private constructor(
    private readonly renderer: Renderer,
    readonly canvas: HTMLCanvasElement,
    map: WorldMap,
    sheet: Sheet,
  ) {
    this.textures = new SheetTextures(sheet);
    this.personArt = { figures: new FigureTextures(), strips: new AuraStrips(sheet) };
    this.layers = {
      auras: new Container({ sortableChildren: true }),
      shadows: new Container(),
      sorted: new Container({ sortableChildren: true, isRenderGroup: true }),
      air: new Container(),
      bars: new Container(),
      names: new Container({ sortableChildren: true }),
      bubbles: new Container(),
    };
    this.terrain = new Terrain(map, sheet, this.textures.whole, this.layers.sorted);
    const floor = new Container();
    const texts = new Container();
    this.targetMark = this.textures.sprite(TARGET);
    this.allyMark = this.textures.sprite(TARGET);
    this.allyMark.tint = ALLY_TINT;
    this.effects = new EffectLayer(this.textures, floor, this.layers.air);
    this.rain = new RainLayer(this.textures, floor);
    this.texts = new FloatingTexts(texts);
    this.signs = new Signs(map, this.layers.names);
    const { auras, shadows, sorted, air, bars, names, bubbles } = this.layers;
    this.field.addChild(
      this.terrain.ground, auras, this.slams.view, floor, this.reachMark, shadows, this.allyMark,
      this.targetMark, this.rain.behind, sorted, air, this.rain.front,
    );
    this.overlay.addChild(bars, names, texts, bubbles);
    this.stage.addChild(this.field, this.overlay);
    this.resize();
    window.addEventListener('resize', () => this.resize());
  }

  /**
   * 셰이더와 글자 그림은 처음 쓸 때 만들어지고, 처음 온 컴퓨터에서는 그동안 화면이 0.1초 넘게 멈춘다.
   * 게임 중에 멈추지 않도록 한 번 싸우는 장면을 화면 밖에 미리 그린다.
   */
  private warmUp(map: WorldMap): void {
    const world = new World(map);
    const at = { x: 0, y: 0, dir: Dir.Down };
    const damage = { src: 1, dst: 2, amount: 1, hp_pct: 50 };
    const lasting = { value: 1, ms: 9, src: 1 };
    world.apply(
      {
        tick: 1,
        msgs: [
          {
            type: 'Welcome', version: 0, self_id: 1, map_hash: 0, ...at, guest: true, admin: false,
            look: 0, name: '가',
          },
          { type: 'EnterMonster', id: 2, kind: 1, ...at, hp_pct: 100 },
          {
            type: 'EnterPlayer', id: 3, ...at, level: 1, hp_pct: 100, weapon: 1, weapon_plus: 0, armor: 0,
            accessory: 0, flags: 0,
            rebirths: 5, step_ms: STEP_MS, look: 0, name: '나',
          },
          { type: 'Hit', ...damage, kind: HitKind.Normal },
          { type: 'Hit', ...damage, kind: HitKind.Skill },
          { type: 'Hit', ...damage, kind: HitKind.OverTime },
          { type: 'Hit', ...damage, src: 2, dst: 1, kind: HitKind.Normal },
          { type: 'Hit', ...damage, src: 2, dst: 1, kind: HitKind.Blocked },
          { type: 'SkillFx', src: 3, skill: HEALING_TOUCH, x: 0, y: 0 },
          { type: 'Hit', ...damage, src: 3, dst: 1, kind: HitKind.Heal },
          { type: 'Reward', exp: 1, gold: 1, help: true },
          { type: 'Status', id: 1, status: StatusKind.shield, ...lasting },
          { type: 'Status', id: 2, status: StatusKind.taunt, ...lasting },
          { type: 'Status', id: 1, status: StatusKind.rain, ...lasting },
          { type: 'Status', id: 3, status: StatusKind.rain, ...lasting },
          { type: 'Slam', x: 0, y: 0, radius: 2, ms: 9 },
        ],
      },
      0,
    );
    const marks = { target: world.entities.get(2) as Monster, ally: world.self, reach: 1 };
    this.draw(TOWN_CENTER, world, marks, 0);
    this.say(world.self!, '가', 0);
    this.draw(TOWN_CENTER, world, marks, 0);
  }

  /** `world`가 없으면 `focus`가 비추는 마을만 그린다. */
  draw(
    focus: Pick<Pose, 'x' | 'y'>,
    world: World | null,
    marks: Marks | null,
    now: number,
  ): void {
    const { camera } = this;
    const stirs = world?.effects.stirs ?? [];
    camera.follow(focus, reducesMotion() ? undefined : shakeOf(stirs, now));
    this.field.position.set(camera.originX, camera.originY);
    this.terrain.update(camera);
    this.signs.draw(camera, this.pixelRatio);
    this.drawActors(world, marks ?? NO_MARKS, now);
    this.drawReach(focus, marks?.reach ?? 0);
    this.slams.draw(world?.slams ?? [], now);
    this.effects.draw(world, camera, now);
    this.rain.draw(world, camera, now);
    const dusk = blend(WHITE, DUSK, Math.max(duskOf(stirs, now), this.rain.strength * RAIN_DUSK));
    this.terrain.dye(multiply(this.light.shine(focus, reducesMotion(), now), dusk));
    this.texts.draw(world, camera, now);
    this.renderer.render(this.stage);
  }

  say(character: Character, message: string, now: number): void {
    this.actors.get(character)?.say(message, now);
  }

  /** `character`의 몸에 쓰인 사람 그림의 열쇠. 화면에 없거나 사람이 아니면 null. */
  figureOf(character: Character): string | null {
    return this.actors.get(character)?.figureKey ?? null;
  }

  /** 그려 둔 사람 그림의 수. 쉬고 있는 것도 센다. */
  get figureCount(): number {
    return this.personArt.figures.size;
  }

  /** 창 안의 좌표에 있는 캐릭터. 겹쳐 있으면 몬스터가 먼저고, 그다음은 가운데가 더 가까운 쪽. */
  characterAt(clientX: number, clientY: number): Character | null {
    let best: Character | null = null;
    let shortest = Infinity;
    for (const [character, actor] of this.actors) {
      if (character.dead) continue;
      const far = actor.hitTest(clientX * this.pixelRatio, clientY * this.pixelRatio, this.camera);
      if (far === null) continue;
      const rank = far + (character.kind === 'monster' ? 0 : 1e6);
      if (rank >= shortest) continue;
      best = character;
      shortest = rank;
    }
    return best;
  }

  /** 창 안의 좌표가 가리키는 맵 위의 점. 칸 좌표를 소수까지 센다. */
  tileAt(clientX: number, clientY: number): { x: number; y: number } {
    const { originX, originY, zoom } = this.camera;
    const size = TILE_PX * zoom;
    return {
      x: (clientX * this.pixelRatio - originX) / size,
      y: (clientY * this.pixelRatio - originY) / size,
    };
  }

  /** 필살기가 채울 화면. */
  get view(): View {
    return { ...this.camera.half, calm: reducesMotion() };
  }

  isOnScreen({ x, y }: { x: number; y: number }): boolean {
    const { left, top, right, bottom } = this.camera.visibleTiles();
    return x >= left && x <= right && y >= top && y <= bottom;
  }

  private drawActors(world: World | null, { target, ally }: Marks, now: number): void {
    this.frame += 1;
    this.personArt.figures.tick();
    this.targetMark.visible = target !== null;
    this.allyMark.visible = ally !== null;
    if (world?.self) {
      const me = world.me.pose(now);
      const mine = this.drawActor(world.self, me, false, now);
      const fighting = isFighting(world.self, now);
      if (!showsMyName(world, now)) mine.hideName();
      if (ally?.kind === 'self') this.mark(this.allyMark, me);
      for (const entity of world.entities.values()) {
        const pose = entity.motion.sample(now);
        const actor = this.drawActor(entity, pose, entity === target || entity === ally, now);
        if (entity.kind === 'monster') actor.warn(threatOf(entity.race, world.stats));
        if (entity.kind === 'monster') actor.showBehind(pose, me, mine, now);
        // 싸우는 동안 같은 칸 사람의 이름이 내 그림에 붙거나 내 이름과 겹쳐 보이지 않게 한다.
        if (entity.kind === 'player' && fighting && overlaps(pose, me)) actor.hideName();
        if (entity === target) this.mark(this.targetMark, pose);
        if (entity === ally) this.mark(this.allyMark, pose);
      }
      for (const { monster, at } of world.fallen) {
        const age = Math.max(0, now - at);
        if (age >= FALL_MS) continue;
        this.actorOf(monster).updateFallen(monster.motion.sample(now), age, this.camera, now);
      }
    }
    for (const [character, actor] of this.actors) {
      if (actor.drawnIn === this.frame) continue;
      actor.destroy();
      this.actors.delete(character);
    }
  }

  private mark(sprite: Sprite, { x, y }: Pose): void {
    const { zoom } = this.camera;
    sprite.position.set(this.camera.footX(x) / zoom, this.camera.footY(y) / zoom - 2);
  }

  /** 사거리를 네모로 두른다. 0이면 지운다. */
  private drawReach({ x, y }: Pick<Pose, 'x' | 'y'>, reach: number): void {
    if (reach !== this.shownReach) {
      this.shownReach = reach;
      const size = (reach * 2 + 1) * TILE_PX;
      this.reachMark.clear();
      if (reach > 0) {
        this.reachMark
          .rect(-size / 2, -size / 2, size, size)
          .fill({ color: REACH_COLOR, alpha: 0.08 })
          .stroke({ color: REACH_COLOR, alpha: 0.7, width: 1, alignment: 1 });
      }
    }
    this.reachMark.position.set(Math.round((x + 0.5) * TILE_PX), Math.round((y + 0.5) * TILE_PX));
  }

  private drawActor(character: Character, pose: Pose, targeted: boolean, now: number): Actor {
    const actor = this.actorOf(character);
    actor.update(pose, targeted, this.camera, now);
    return actor;
  }

  private actorOf(character: Character): Actor {
    let actor = this.actors.get(character);
    if (!actor) {
      actor = new Actor(character, this.textures, this.personArt, this.layers, this.pixelRatio);
      this.actors.set(character, actor);
    }
    actor.drawnIn = this.frame;
    return actor;
  }

  /** 캔버스의 1픽셀이 화면의 실제 픽셀 하나와 맞게 한다. */
  private resize(): void {
    const ratio = window.devicePixelRatio;
    const width = Math.round(window.innerWidth * ratio);
    const height = Math.round(window.innerHeight * ratio);
    this.renderer.resize(width, height);
    this.canvas.style.width = `${width / ratio}px`;
    this.canvas.style.height = `${height / ratio}px`;
    this.camera.resize(width, height);
    this.field.scale.set(this.camera.zoom);
    this.overlay.scale.set(ratio);
    if (ratio !== this.pixelRatio) {
      this.pixelRatio = ratio;
      // 글자를 새 비율로 다시 굽도록 모두 새로 만든다.
      for (const actor of this.actors.values()) actor.destroy();
      this.actors.clear();
      this.signs.bake();
      this.texts.bake(ratio);
    }
  }
}
