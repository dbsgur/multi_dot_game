import { CanvasSource, Rectangle, Sprite, Texture } from 'pixi.js';
import type { Sheet } from './sheet';

/** `Sheet`의 그림을 Pixi 텍스처로 바꾼다. */
export class SheetTextures {
  /** 타일을 한 번에 그리는 메시가 쓰는 시트 전체. */
  readonly whole: Texture;
  private readonly blank: Texture;
  private readonly cache = new Map<string, Texture>();
  private readonly blankCache = new Map<string, Texture>();

  constructor(private readonly sheet: Sheet) {
    this.whole = sheetTexture(sheet.canvas);
    this.blank = sheetTexture(silhouettes(sheet.canvas));
  }

  sprite(name: string): Sprite {
    const sprite = new Sprite();
    this.apply(sprite, name);
    return sprite;
  }

  /** `lit`이면 모양 그대로 하얗게 그린다. */
  apply(sprite: Sprite, name: string, lit = false): void {
    const { anchorX, anchorY } = this.sheet.frame(name);
    sprite.texture = lit
      ? this.cut(name, this.blank, this.blankCache)
      : this.cut(name, this.whole, this.cache);
    sprite.anchor.set(anchorX, anchorY);
  }

  private cut(name: string, from: Texture, cache: Map<string, Texture>): Texture {
    let texture = cache.get(name);
    if (!texture) {
      const { x, y, w, h } = this.sheet.frame(name);
      texture = new Texture({ source: from.source, frame: new Rectangle(x, y, w, h) });
      cache.set(name, texture);
    }
    return texture;
  }
}

function sheetTexture(canvas: HTMLCanvasElement): Texture {
  return new Texture({ source: new CanvasSource({ resource: canvas, scaleMode: 'nearest' }) });
}

/** 모든 그림을 한 색으로 칠한 시트. 색조(tint)로는 어둡게만 만들 수 있어 따로 둔다. */
function silhouettes(sheet: HTMLCanvasElement): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  canvas.width = sheet.width;
  canvas.height = sheet.height;
  const ctx = canvas.getContext('2d')!;
  ctx.drawImage(sheet, 0, 0);
  ctx.globalCompositeOperation = 'source-in';
  ctx.fillStyle = '#fbf5e3';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  return canvas;
}
