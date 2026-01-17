import { Container, type Renderer, type Sprite, autoDetectRenderer } from 'pixi.js';
import { SKILLS } from '../game/data';
import { MAP_SIZE, type WorldMap } from '../game/map';
import type { Pose } from '../game/motion';
import { type Character, FALL_MS, type Monster, World } from '../game/world';
import { Dir, HitKind, StatusKind } from '../net/protocol';
import { Actor, type Layers } from './actor';
import { EffectLayer } from './effect-layer';
import { FloatingTexts } from './floating-texts';
import { type Sheet, TARGET } from './sheet';
import { Terrain } from './terrain';
import { SheetTextures } from './textures';
import { Camera } from './viewport';

const BACKGROUND = 0x1d1a26;
const HEALING_BREEZE = [...SKILLS.values()].find(({ key }) => key === 'healing_breeze')!.id;

/** 게임 화면. 상태를 갖지 않고 `World`를 매 프레임 그대로 옮겨 그린다. */
export class Scene {
  private readonly stage = new Container();
  /** 그림 픽셀 단위. 정수 배율로 확대된다. */
  private readonly field = new Container();
  /** CSS 픽셀 단위. 글자는 확대하지 않는다. */
  private readonly overlay = new Container();
  private readonly layers: Layers;
  private readonly textures: SheetTextures;
  private readonly terrain: Terrain;
  private readonly effects: EffectLayer;
  private readonly texts: FloatingTexts;
  private readonly targetMark: Sprite;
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
    this.layers = {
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
    this.effects = new EffectLayer(this.textures, floor, this.layers.air);
    this.texts = new FloatingTexts(texts);
    const { shadows, sorted, air, bars, names, bubbles } = this.layers;
    this.field.addChild(this.terrain.ground, floor, shadows, this.targetMark, sorted, air);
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
    world.apply(
      {
        tick: 1,
        msgs: [
          {
            type: 'Welcome', version: 0, self_id: 1, map_hash: 0, ...at, job: 0, guest: true,
            admin: false, name: '가',
          },
          { type: 'EnterMonster', id: 2, kind: 1, ...at, hp_pct: 100 },
          { type: 'Hit', ...damage, kind: HitKind.Normal },
          { type: 'Hit', ...damage, kind: HitKind.Skill },
          { type: 'Hit', ...damage, src: 2, dst: 1, kind: HitKind.Normal },
          { type: 'SkillFx', src: 1, skill: HEALING_BREEZE, x: 0, y: 0 },
          { type: 'Hit', ...damage, src: 1, dst: 1, kind: HitKind.Heal },
          { type: 'Reward', exp: 1, gold: 0 },
          { type: 'Status', id: 1, status: StatusKind.Guard, ms: 1 },
        ],
      },
      0,
    );
    const middle = { x: MAP_SIZE / 2, y: MAP_SIZE / 2 };
    const target = world.entities.get(2) as Monster;
    this.draw(middle, world, target, 0);
    this.say(world.self!, '가', 0);
    this.draw(middle, world, target, 0);
  }

  /** `world`가 없으면 `focus`가 비추는 마을만 그린다. */
  draw(
    focus: Pick<Pose, 'x' | 'y'>,
    world: World | null,
    target: Monster | null,
    now: number,
  ): void {
    const { camera } = this;
    camera.follow(focus);
    this.field.position.set(camera.originX, camera.originY);
    this.terrain.update(camera);
    this.drawActors(world, target, now);
    this.effects.draw(world, camera, now);
    this.texts.draw(world, camera, now);
    this.renderer.render(this.stage);
  }

  say(character: Character, message: string, now: number): void {
    this.actors.get(character)?.say(message, now);
  }

  /** 창 안의 좌표에 있는 몬스터. 겹쳐 있으면 가운데가 더 가까운 쪽. */
  monsterAt(clientX: number, clientY: number): Monster | null {
    let best: Monster | null = null;
    let shortest = Infinity;
    for (const [character, actor] of this.actors) {
      if (character.kind !== 'monster' || character.dead) continue;
      const far = actor.hitTest(clientX * this.pixelRatio, clientY * this.pixelRatio, this.camera);
      if (far === null || far >= shortest) continue;
      best = character;
      shortest = far;
    }
    return best;
  }

  isOnScreen({ x, y }: { x: number; y: number }): boolean {
    const { left, top, right, bottom } = this.camera.visibleTiles();
    return x >= left && x <= right && y >= top && y <= bottom;
  }

  private drawActors(world: World | null, target: Monster | null, now: number): void {
    this.frame += 1;
    this.targetMark.visible = target !== null;
    if (world?.self) {
      this.drawActor(world.self, world.me.pose(now), false, now);
      for (const entity of world.entities.values()) {
        const pose = entity.motion.sample(now);
        this.drawActor(entity, pose, entity === target, now);
        if (entity === target) {
          this.targetMark.position.set(
            this.camera.footX(pose.x) / this.camera.zoom,
            this.camera.footY(pose.y) / this.camera.zoom - 2,
          );
        }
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

  private drawActor(character: Character, pose: Pose, targeted: boolean, now: number): void {
    this.actorOf(character).update(pose, targeted, this.camera, now);
  }

  private actorOf(character: Character): Actor {
    let actor = this.actors.get(character);
    if (!actor) {
      actor = new Actor(character, this.textures, this.layers, this.pixelRatio);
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
      this.texts.bake(ratio);
    }
  }
}
