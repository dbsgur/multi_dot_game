import { CanvasSource, Container, Rectangle, Sprite, Texture } from 'pixi.js';
import type { OutlineColor } from '../game/aura';
import { outlineTint, traceOutline } from './outline-shape';
import type { Sheet } from './sheet';

const SHEET_WIDTH = 1024;
/** 옆 그림이 비치지 않게 띄우는 간격. */
const GAP = 2;

interface Traced {
  readonly anchorX: number;
  readonly anchorY: number;
  readonly whole: Texture;
  /** 위에서부터 한 줄씩 자른 것. 무지개를 처음 그릴 때 만든다. */
  rows: readonly Texture[] | null;
}

/**
 * 사람 그림마다의 하얀 테두리. 자세와 방향과 무기마다 모양이 달라 원래 그림에서 떠낸다.
 * 게임 중에 멈추지 않게 처음에 모두 만든다.
 */
export class OutlineTextures {
  private readonly traced = new Map<string, Traced>();

  constructor(sheet: Sheet) {
    const people = sheet.people();
    const spots: Rectangle[] = [];
    let [x, y, tall] = [0, 0, 0];
    for (const name of people) {
      const { w, h } = sheet.frame(name);
      if (x + w + 2 > SHEET_WIDTH) [x, y, tall] = [0, y + tall + GAP, 0];
      spots.push(new Rectangle(x, y, w + 2, h + 2));
      x += w + 2 + GAP;
      tall = Math.max(tall, h + 2);
    }
    const canvas = document.createElement('canvas');
    canvas.width = SHEET_WIDTH;
    canvas.height = y + tall;
    const ctx = canvas.getContext('2d')!;
    const { width, height } = sheet.canvas;
    const pixels = sheet.canvas.getContext('2d')!.getImageData(0, 0, width, height);
    const source = new CanvasSource({ resource: canvas, scaleMode: 'nearest' });
    people.forEach((name, i) => {
      const body = sheet.frame(name);
      const spot = spots[i]!;
      ctx.putImageData(new ImageData(traceOutline(pixels, body), spot.width, spot.height), spot.x, spot.y);
      this.traced.set(name, {
        anchorX: (body.anchorX * body.w + 1) / spot.width,
        anchorY: (body.anchorY * body.h + 1) / spot.height,
        whole: new Texture({ source, frame: spot }),
        rows: null,
      });
    });
  }

  of(name: string): Traced {
    const traced = this.traced.get(name);
    if (!traced) throw new Error(`테두리가 없습니다: ${name}`);
    return traced;
  }
}

/** 한 사람의 몸을 따라 도는 한 칸 두께의 선. */
export class BodyOutline {
  readonly view = new Container();
  /** 한 색이면 하나, 무지개면 줄마다 하나. */
  private readonly parts: Sprite[] = [];
  private shown: { traced: Traced; color: OutlineColor; beat: number } | null = null;

  constructor(private readonly textures: OutlineTextures) {}

  /** `name`은 지금 몸에 쓰는 그림. */
  draw(name: string, mirrored: boolean, color: OutlineColor, beat: number): void {
    this.view.scale.x = mirrored ? -1 : 1;
    const traced = this.textures.of(name);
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
