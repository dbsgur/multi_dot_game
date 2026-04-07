import { CanvasSource, Texture } from 'pixi.js';
import type { Lines, Traced } from './body-outline';
import { spreadGlow, traceEdge } from './outline-shape';
import { type Sheet, edgeName } from './sheet';
import { shelve } from './shelves';

const SHEET_WIDTH = 1024;
/** 검은 오라의 안쪽을 따라 도는 빛의 두께. */
export const RIM_REACH = 2;
/** 빛이 번지는 거리들. 강화의 오라가 쓰는 것만 만든다. */
export const REACHES = [RIM_REACH, 3, 4, 5, 6] as const;

/** 번지는 빛 한 장과, 발에서 잰 그 왼쪽 위의 자리. */
export interface Spread {
  readonly texture: Texture;
  readonly x: number;
  readonly y: number;
}

/** 사람 그림 한 장에서 무기가 보이는 자리. */
export interface WeaponEdge {
  readonly line: Traced;
  /** 둘레의 선이 지나는 칸들. 발에서 잰다. */
  readonly spots: readonly (readonly [number, number])[];
  /** 번지는 거리마다의 빛. */
  readonly spreads: ReadonlyMap<number, Spread>;
}

/**
 * 사람 그림마다의 무기 둘레 선과 거기서 번지는 빛. 그림 묶음에 담긴 무기 자리에서 떠낸다.
 * 게임 중에 멈추지 않게 처음에 모두 만든다.
 */
export class EdgeTextures implements Lines {
  private readonly edges = new Map<string, WeaponEdge>();

  constructor(sheet: Sheet) {
    const people = sheet.armedPeople();
    const boxes = people.map((name) => sheet.frame(edgeName(name)));
    const sizes = boxes.flatMap(({ w, h }) => [
      { w, h },
      ...REACHES.map((reach) => ({ w: w + reach * 2, h: h + reach * 2 })),
    ]);
    const { spots, height } = shelve(sizes, SHEET_WIDTH);
    const canvas = document.createElement('canvas');
    canvas.width = SHEET_WIDTH;
    canvas.height = Math.max(1, height);
    const ctx = canvas.getContext('2d')!;
    const { width: sheetWidth, height: sheetHeight } = sheet.canvas;
    const pixels = sheet.canvas.getContext('2d')!.getImageData(0, 0, sheetWidth, sheetHeight);
    const source = new CanvasSource({ resource: canvas, scaleMode: 'nearest' });
    const each = REACHES.length + 1;
    people.forEach((name, i) => {
      const box = boxes[i]!;
      const [footX, footY] = [box.anchorX * box.w, box.anchorY * box.h];
      const traced = traceEdge(pixels, box);
      const put = (data: Uint8ClampedArray<ArrayBuffer>, at: number) => {
        const spot = spots[i * each + at]!;
        ctx.putImageData(new ImageData(data, spot.width, spot.height), spot.x, spot.y);
        return new Texture({ source, frame: spot });
      };
      const line = { anchorX: box.anchorX, anchorY: box.anchorY, whole: put(traced.line, 0), rows: null };
      const spreads = REACHES.map((reach, at) => {
        const texture = put(spreadGlow(traced.held, box.w, box.h, reach), at + 1);
        return [reach, { texture, x: -footX - reach, y: -footY - reach }] as const;
      });
      this.edges.set(name, {
        line,
        spots: traced.spots.map(([x, y]) => [x - footX, y - footY] as const),
        spreads: new Map(spreads),
      });
    });
  }

  /** `name`은 사람 그림. 무기 자리가 담겨 있지 않으면 null. */
  find(name: string): WeaponEdge | null {
    return this.edges.get(name) ?? null;
  }

  of(name: string): Traced {
    const edge = this.edges.get(name);
    if (!edge) throw new Error(`무기 자리가 없습니다: ${name}`);
    return edge.line;
  }
}
