import { Container, type Renderer, autoDetectRenderer } from 'pixi.js';
import { MAP_SIZE, type WorldMap } from '../game/map';
import type { Pose } from '../game/motion';
import type { World } from '../game/world';
import { Actor, type Layers, type Look } from './actor';
import type { NameTone } from './labels';
import type { Sheet } from './sheet';
import { Terrain } from './terrain';
import { SheetTextures } from './textures';
import { Camera } from './viewport';

const BACKGROUND = 0x1d1a26;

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
  private readonly camera = new Camera();
  private readonly actors = new Map<number, { source: object; actor: Actor }>();
  private pixelRatio = 1;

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
    scene.warmUp();
    return scene;
  }

  private constructor(
    private readonly renderer: Renderer,
    private readonly canvas: HTMLCanvasElement,
    map: WorldMap,
    sheet: Sheet,
  ) {
    this.textures = new SheetTextures(sheet);
    this.layers = {
      shadows: new Container(),
      sorted: new Container({ sortableChildren: true, isRenderGroup: true }),
      names: new Container({ sortableChildren: true }),
      bubbles: new Container(),
    };
    this.terrain = new Terrain(map, sheet, this.textures.whole, this.layers.sorted);
    this.field.addChild(this.terrain.ground, this.layers.shadows, this.layers.sorted);
    this.overlay.addChild(this.layers.names, this.layers.bubbles);
    this.stage.addChild(this.field, this.overlay);
    this.resize();
    window.addEventListener('resize', () => this.resize());
  }

  /**
   * 셰이더는 처음 쓸 때 만들어지고, 처음 온 컴퓨터에서는 그동안 화면이 0.1초 넘게 멈춘다.
   * 게임에 들어간 순간에 멈추지 않도록 바닥, 캐릭터, 이름, 말풍선을 미리 한 번 그린다.
   */
  private warmUp(): void {
    const actor = this.createActor({ kind: 'player', job: 0 }, '가', 'player');
    actor.say('가', 0);
    // 화면 밖에 둔다.
    actor.update({ x: -MAP_SIZE, y: -MAP_SIZE, dir: 0, frame: 0, walking: false }, this.camera, 0);
    this.draw({ x: MAP_SIZE / 2, y: MAP_SIZE / 2 }, null, 0);
    actor.destroy();
  }

  /** `world`가 없으면 `focus`가 비추는 마을만 그린다. */
  draw(focus: Pick<Pose, 'x' | 'y'>, world: World | null, now: number): void {
    const { camera } = this;
    camera.follow(focus);
    this.field.position.set(camera.originX, camera.originY);
    this.terrain.update(camera);
    this.drawActors(world, now);
    this.renderer.render(this.stage);
  }

  say(id: number, message: string, now: number): void {
    this.actors.get(id)?.actor.say(message, now);
  }

  private drawActors(world: World | null, now: number): void {
    const seen = new Set<number>();
    const place = (id: number, source: object, pose: Pose, create: () => Actor) => {
      seen.add(id);
      let entry = this.actors.get(id);
      // id는 다시 쓰이므로 같은 번호라도 다른 캐릭터일 수 있다.
      if (entry && entry.source !== source) {
        entry.actor.destroy();
        entry = undefined;
      }
      if (!entry) {
        entry = { source, actor: create() };
        this.actors.set(id, entry);
      }
      entry.actor.update(pose, this.camera, now);
    };

    if (world?.self) {
      const { self, me, entities } = world;
      place(self.id, self, me.pose(now), () =>
        this.createActor({ kind: 'player', job: self.job }, self.name, 'self'),
      );
      for (const entity of entities.values()) {
        place(entity.id, entity, entity.motion.sample(now), () =>
          entity.kind === 'player'
            ? this.createActor(entity, entity.name, entity.admin ? 'admin' : 'player')
            : this.createActor(entity, entity.name, 'monster'),
        );
      }
    }
    for (const [id, { actor }] of this.actors) {
      if (seen.has(id)) continue;
      actor.destroy();
      this.actors.delete(id);
    }
  }

  private createActor(look: Look, name: string, tone: NameTone): Actor {
    return new Actor(look, name, tone, this.textures, this.layers, this.pixelRatio);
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
      for (const { actor } of this.actors.values()) actor.destroy();
      this.actors.clear();
    }
  }
}
