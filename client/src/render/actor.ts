import { Container, Sprite, type Text } from 'pixi.js';
import type { Pose } from '../game/motion';
import { type NameTone, createBubble, createNameTag } from './labels';
import { SHADOW, isMirrored, monsterName, playerName } from './sheet';
import type { SheetTextures } from './textures';
import { type Camera, TILE_PX } from './viewport';

export type Look = { kind: 'player'; job: number } | { kind: 'monster'; key: string };

const MONSTER_FRAME_MS = 400;
const NAME_GAP = 2;

export interface Layers {
  shadows: Container;
  sorted: Container;
  names: Container;
  bubbles: Container;
}

/** 화면에 보이는 캐릭터 하나의 그림, 그림자, 이름, 말풍선. */
export class Actor {
  private readonly body = new Sprite();
  private readonly shadow: Sprite;
  private readonly name: Text;
  private bubble: { view: Container; until: number } | null = null;
  private shownFrame = '';

  constructor(
    private readonly look: Look,
    name: string,
    tone: NameTone,
    private readonly textures: SheetTextures,
    private readonly layers: Layers,
    private readonly pixelRatio: number,
  ) {
    this.shadow = textures.sprite(SHADOW);
    this.name = createNameTag(name, tone, pixelRatio);
    // 사람이 몰려도 내 이름은 가려지지 않는다.
    this.name.zIndex = tone === 'self' ? 1 : 0;
    layers.shadows.addChild(this.shadow);
    layers.sorted.addChild(this.body);
    layers.names.addChild(this.name);
  }

  say(message: string, now: number): void {
    this.clearBubble();
    const view = createBubble(message, this.pixelRatio);
    this.layers.bubbles.addChild(view);
    this.bubble = { view, until: now + 3500 + message.length * 60 };
  }

  update(pose: Pose, camera: Camera, now: number): void {
    const footX = camera.footX(pose.x);
    const footY = camera.footY(pose.y);
    this.draw(pose, now);
    this.body.position.set(footX / camera.zoom, footY / camera.zoom);
    this.body.zIndex = pose.y * TILE_PX + TILE_PX + 0.5;
    this.shadow.position.set(footX / camera.zoom, footY / camera.zoom - 2);

    const headX = camera.originX + footX;
    const headY = camera.originY + footY - this.body.height * camera.zoom;
    const { pixelRatio } = this;
    const nameTop = headY - (this.name.height + NAME_GAP) * pixelRatio;
    this.name.position.set(
      Math.round(headX - (this.name.width * pixelRatio) / 2) / pixelRatio,
      Math.round(nameTop) / pixelRatio,
    );
    if (this.bubble && now >= this.bubble.until) this.clearBubble();
    this.bubble?.view.position.set(
      Math.round(headX) / pixelRatio,
      Math.round(nameTop - NAME_GAP * pixelRatio) / pixelRatio,
    );
  }

  destroy(): void {
    this.clearBubble();
    this.body.destroy();
    this.shadow.destroy();
    this.name.destroy();
  }

  private draw(pose: Pose, now: number): void {
    const frame =
      this.look.kind === 'player'
        ? playerName(this.look.job, pose.dir, pose.frame)
        : monsterName(this.look.key, Math.floor(now / MONSTER_FRAME_MS) % 2);
    if (frame !== this.shownFrame) {
      this.shownFrame = frame;
      this.textures.apply(this.body, frame);
    }
    this.body.scale.x = isMirrored(pose.dir) ? -1 : 1;
  }

  private clearBubble(): void {
    this.bubble?.view.destroy({ children: true });
    this.bubble = null;
  }
}
