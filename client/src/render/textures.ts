import { CanvasSource, Rectangle, Sprite, Texture } from 'pixi.js';
import type { Sheet } from './sheet';

/** `Sheet`의 그림을 Pixi 텍스처로 바꾼다. */
export class SheetTextures {
  /** 타일을 한 번에 그리는 메시가 쓰는 시트 전체. */
  readonly whole: Texture;
  private readonly cache = new Map<string, Texture>();

  constructor(private readonly sheet: Sheet) {
    this.whole = new Texture({
      source: new CanvasSource({ resource: sheet.canvas, scaleMode: 'nearest' }),
    });
  }

  sprite(name: string): Sprite {
    const sprite = new Sprite();
    this.apply(sprite, name);
    return sprite;
  }

  apply(sprite: Sprite, name: string): void {
    const { anchorX, anchorY } = this.sheet.frame(name);
    sprite.texture = this.texture(name);
    sprite.anchor.set(anchorX, anchorY);
  }

  private texture(name: string): Texture {
    let texture = this.cache.get(name);
    if (!texture) {
      const { x, y, w, h } = this.sheet.frame(name);
      texture = new Texture({ source: this.whole.source, frame: new Rectangle(x, y, w, h) });
      this.cache.set(name, texture);
    }
    return texture;
  }
}
