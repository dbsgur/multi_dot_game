import type { Container, Text } from 'pixi.js';
import type { WorldMap } from '../game/map';
import { type Npc, Npcs } from '../game/npcs';
import { createNameTag } from './labels';
import type { Camera } from './viewport';

/** 그림 픽셀 단위. 사람 그림의 머리 바로 위다. */
const ABOVE = 29;

/** 상점과 대장간을 처음 온 사람도 알아보게 머리 위에 적는다. */
export class Signs {
  private readonly npcs: readonly Npc[];
  private tags: Text[] = [];

  constructor(
    map: WorldMap,
    private readonly layer: Container,
  ) {
    this.npcs = new Npcs(map).all;
  }

  bake(pixelRatio: number): void {
    for (const tag of this.tags) tag.destroy();
    this.tags = this.npcs.map(({ name }) => createNameTag(name, 'npc', pixelRatio));
    this.layer.addChild(...this.tags);
  }

  draw(camera: Camera, pixelRatio: number): void {
    this.npcs.forEach(({ x, y }, i) => {
      const tag = this.tags[i]!;
      const headX = camera.originX + camera.footX(x);
      const headY = camera.originY + camera.footY(y) - ABOVE * camera.zoom;
      // 글자가 번지지 않게 실제 픽셀에 맞춘다.
      tag.position.set(
        Math.round(headX - (tag.width * pixelRatio) / 2) / pixelRatio,
        Math.round(headY - tag.height * pixelRatio) / pixelRatio,
      );
    });
  }
}
