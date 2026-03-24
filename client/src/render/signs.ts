import type { Container, Text } from 'pixi.js';
import type { WorldMap } from '../game/map';
import { SIGNS, signText } from '../game/zones';
import { createNameTag } from './labels';
import type { Camera } from './viewport';

/** 그림의 맨 위. 발에서 잰 그림 픽셀이다. */
const TOP = { npc: 29, sign: 23 };
/** 글은 칸보다 넓어서 이만큼 밖에 있어도 화면에 걸친다. */
const AROUND = 5;

interface Label {
  text: string;
  x: number;
  y: number;
  top: number;
  /** 처음 보일 때 만든다. */
  tag?: Text;
}

/** 상인의 이름과 팻말의 글. 처음 온 사람도 알아보게 그림 위에 적는다. */
export class Signs {
  private readonly labels: readonly Label[];

  constructor(
    map: WorldMap,
    private readonly layer: Container,
  ) {
    this.labels = [
      ...map.npcs.all.map(({ name, x, y }) => ({ text: name, x, y, top: TOP.npc })),
      ...SIGNS.map((sign) => ({ text: signText(sign), x: sign.x, y: sign.y, top: TOP.sign })),
    ];
  }

  /** 글자를 새 비율로 다시 굽게 한다. */
  bake(): void {
    for (const label of this.labels) {
      label.tag?.destroy();
      delete label.tag;
    }
  }

  draw(camera: Camera, pixelRatio: number): void {
    const { left, top, right, bottom } = camera.visibleTiles();
    for (const label of this.labels) {
      const { x, y } = label;
      const seen = x >= left - AROUND && x <= right + AROUND && y >= top && y <= bottom + AROUND;
      if (label.tag) label.tag.visible = seen;
      if (!seen) continue;
      label.tag ??= this.layer.addChild(createNameTag(label.text, 'npc', pixelRatio));
      const { tag } = label;
      const headX = camera.originX + camera.footX(x);
      const headY = camera.originY + camera.footY(y) - label.top * camera.zoom;
      // 글자가 번지지 않게 실제 픽셀에 맞춘다.
      tag.position.set(
        Math.round(headX - (tag.width * pixelRatio) / 2) / pixelRatio,
        Math.round(headY - tag.height * pixelRatio) / pixelRatio,
      );
    }
  }
}
