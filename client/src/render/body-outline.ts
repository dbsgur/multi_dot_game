import { Container, Rectangle, Sprite, Texture } from 'pixi.js';
import type { OutlineColor } from '../game/aura';
import { outlineTint } from './outline-shape';

/** 그림 한 장을 따라 그은 하얀 선. 사람의 몸과 무기에서 `FigureSet`이 떠낸다. */
export interface Traced {
  readonly anchorX: number;
  readonly anchorY: number;
  readonly whole: Texture;
  /** 위에서부터 한 줄씩 자른 것. 무지개를 처음 그릴 때 만든다. */
  rows: readonly Texture[] | null;
}

/** 한 사람의 몸이나 무기를 따라 도는 한 칸 두께의 선. */
export class BodyOutline {
  readonly view = new Container();
  /** 한 색이면 하나, 무지개면 줄마다 하나. */
  private readonly parts: Sprite[] = [];
  private shown: { traced: Traced; color: OutlineColor | number; beat: number } | null = null;

  /** `traced`는 지금 몸에 쓰는 그림에서 떠낸 선. `color`를 숫자로 주면 그 색으로 칠한다. */
  draw(traced: Traced, mirrored: boolean, color: OutlineColor | number, beat: number): void {
    this.view.scale.x = mirrored ? -1 : 1;
    const { shown } = this;
    const fits = shown !== null && shown.traced === traced && shown.color === color;
    if (fits && shown.beat === beat) return;
    this.shown = { traced, color, beat };
    const { whole } = traced;
    const pieces = color === 'rainbow' ? (traced.rows ??= sliced(whole)) : [whole];
    if (!fits) this.fit(traced, pieces);
    pieces.forEach((_, i) => (this.parts[i]!.tint = outlineTint(color, whole.height - 1 - i, beat)));
  }

  private fit({ anchorX, anchorY, whole }: Traced, pieces: readonly Texture[]): void {
    while (this.parts.length < pieces.length) this.parts.push(this.view.addChild(new Sprite()));
    this.parts.forEach((part, i) => {
      const piece = pieces[i];
      part.visible = piece !== undefined;
      if (!piece) return;
      part.texture = piece;
      part.position.set(-anchorX * whole.width, i - anchorY * whole.height);
    });
  }
}

function sliced({ source, frame: { x, y, width, height } }: Texture): Texture[] {
  return Array.from({ length: height }, (_, i) => new Texture({ source, frame: new Rectangle(x, y + i, width, 1) }));
}
