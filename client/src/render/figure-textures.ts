import { CanvasSource, type Rectangle, Texture } from 'pixi.js';
import type { Traced } from './body-outline';
import { type Picture, type Pictures, type Pose, POSES, drawFigure, figureKey, whiten } from './figure';
import { spreadGlow, traceEdge, traceOutline } from './outline-shape';
import { type Worn, shownGear } from '../game/worn';
import { shelve } from './shelves';
import { REACHES, type WeaponEdge } from './weapon-edges';

const SHEET_WIDTH = 512;
/** 한 프레임에 새 모습을 그리는 데 쓰는 시간. 여럿이 한꺼번에 나타나도 화면이 멈추지 않는다. */
const BUDGET_MS = 4;
/** 아무도 쓰지 않게 된 그림을 이만큼은 남겨 둔다. 무기를 번갈아 들 때 다시 그리지 않는다. */
const IDLE = 32;

/** 몸 그림 한 장과, 다쳤을 때 번쩍이는 하얀 그림. */
export interface BodyArt {
  readonly texture: Texture;
  readonly lit: Texture;
  readonly anchorX: number;
  readonly anchorY: number;
}

/** 그림 여러 장을 한 장에 놓은 것. */
class Page {
  readonly canvas = document.createElement('canvas');
  readonly source: CanvasSource;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly cut: Texture[] = [];

  constructor(
    private readonly spots: readonly Rectangle[],
    height: number,
  ) {
    this.canvas.width = SHEET_WIDTH;
    this.canvas.height = Math.max(1, height);
    this.ctx = this.canvas.getContext('2d')!;
    this.source = new CanvasSource({ resource: this.canvas, scaleMode: 'nearest' });
  }

  /** `at`번째 자리에 칠하고 그 그림을 돌려준다. */
  put(at: number, data: Uint8ClampedArray<ArrayBuffer>): Texture {
    const spot = this.spots[at]!;
    this.ctx.putImageData(new ImageData(data, spot.width, spot.height), spot.x, spot.y);
    const texture = new Texture({ source: this.source, frame: spot });
    this.cut.push(texture);
    return texture;
  }

  /** 이미 화면에 올린 뒤에 더 칠했으면 다시 올린다. */
  touch(): void {
    this.source.update();
  }

  destroy(): void {
    for (const texture of this.cut) texture.destroy();
    this.source.destroy();
  }
}

/** 빌려주고 돌려받는 그림 한 벌. */
export interface Held {
  readonly key: string;
  holders: number;
  readonly ready: boolean;
  build(): void;
  destroy(): void;
}

/** 한 모습이 장비 한 벌을 한 그림들. 몸은 만들 때, 테두리와 무기의 빛은 처음 찾을 때 떠낸다. */
export class FigureSet implements Held {
  /** 이 그림을 쓰고 있는 것의 수. */
  holders = 0;
  private bodies: Map<Pose, BodyArt> | null = null;
  private outlines: Map<Pose, Traced> | null = null;
  private edges: { page: Page; found: Map<Pose, WeaponEdge | null> } | null = null;
  private readonly pages: Page[] = [];

  constructor(
    readonly key: string,
    private readonly look: number,
    private readonly worn: Worn,
  ) {}

  /** 아직 그리지 않았으면 몸을 찾을 수 없다. */
  get ready(): boolean {
    return this.bodies !== null;
  }

  build(): void {
    if (this.bodies) return;
    const pictures = this.pictures();
    const sizes = POSES.flatMap((pose) => {
      const { w, h } = pictures.get(pose);
      return [{ w, h }, { w, h }];
    });
    const page = this.page(sizes);
    this.bodies = new Map(
      POSES.map((pose, i) => {
        const { data, anchorX, anchorY } = pictures.get(pose);
        return [pose, { texture: page.put(i * 2, data), lit: page.put(i * 2 + 1, whiten(data)), anchorX, anchorY }];
      }),
    );
  }

  body(pose: Pose): BodyArt {
    const body = this.bodies?.get(pose);
    if (!body) throw new Error(`사람 그림이 없습니다: ${this.key} ${pose}`);
    return body;
  }

  /** 몸의 둘레를 한 칸 두께로 두른 하얀 선. 환생한 사람의 테두리다. */
  outline(pose: Pose): Traced {
    this.outlines ??= this.traceOutlines();
    return this.outlines.get(pose)!;
  }

  /** 무기의 둘레 선과 거기서 번지는 빛. 그 자세에서 무기가 보이지 않으면 null. */
  edge(pose: Pose): WeaponEdge | null {
    const pictures = this.pictures();
    if (!this.edges) {
      const sizes = POSES.flatMap((each) => edgeSizes(pictures.get(each)));
      this.edges = { page: this.page(sizes), found: new Map() };
    }
    const { page, found } = this.edges;
    let edge = found.get(pose);
    if (edge === undefined) {
      edge = traceWeapon(pictures.get(pose), page, POSES.indexOf(pose) * (REACHES.length + 1));
      found.set(pose, edge);
      page.touch();
    }
    return edge;
  }

  destroy(): void {
    for (const page of this.pages) page.destroy();
    this.pages.length = 0;
    this.bodies = this.outlines = this.edges = null;
  }

  private pictures(): Pictures {
    return drawFigure(this.look, this.worn);
  }

  private page(sizes: readonly { w: number; h: number }[]): Page {
    const { spots, height } = shelve(sizes, SHEET_WIDTH);
    const page = new Page(spots, height);
    this.pages.push(page);
    return page;
  }

  private traceOutlines(): Map<Pose, Traced> {
    const pictures = this.pictures();
    const page = this.page(POSES.map((pose) => pictures.get(pose)).map(({ w, h }) => ({ w: w + 2, h: h + 2 })));
    return new Map(
      POSES.map((pose, i) => {
        const { w, h, data, anchorX, anchorY } = pictures.get(pose);
        const whole = page.put(i, traceOutline({ data, width: w }, { x: 0, y: 0, w, h }));
        const traced = { anchorX: (anchorX * w + 1) / (w + 2), anchorY: (anchorY * h + 1) / (h + 2), whole, rows: null };
        return [pose, traced];
      }),
    );
  }
}

function edgeSizes({ w, h }: Picture): { w: number; h: number }[] {
  return [{ w, h }, ...REACHES.map((reach) => ({ w: w + reach * 2, h: h + reach * 2 }))];
}

/** `first`는 이 자세의 선이 놓일 자리. 번지는 빛들이 그 뒤를 잇는다. */
function traceWeapon({ w, h, edge, anchorX, anchorY }: Picture, page: Page, first: number): WeaponEdge | null {
  const traced = traceEdge({ data: edge, width: w }, { x: 0, y: 0, w, h });
  if (traced.spots.length === 0) return null;
  const [footX, footY] = [anchorX * w, anchorY * h];
  const spreads = REACHES.map((reach, at) => {
    const texture = page.put(first + 1 + at, spreadGlow(traced.held, w, h, reach));
    return [reach, { texture, x: -footX - reach, y: -footY - reach }] as const;
  });
  return {
    line: { anchorX, anchorY, whole: page.put(first, traced.line), rows: null },
    spots: traced.spots.map(([x, y]) => [x - footX, y - footY] as const),
    spreads: new Map(spreads),
  };
}

/**
 * 모습과 장비마다의 사람 그림. 아틀라스에는 없고, 처음 보일 때 그 자리에서 그린다.
 * 쓰는 곳은 `hold`로 받아 두었다가 다 쓰면 `release`로 돌려준다. 아무도 쓰지 않는 그림은 오래된 것부터 지운다.
 */
export class FigureTextures<T extends Held = FigureSet> {
  private readonly sets = new Map<string, T>();
  /** 아무도 쓰지 않는 것. 오래 쉰 것이 앞에 있다. */
  private readonly idle = new Set<T>();
  /** 아직 그리지 못한 것. 먼저 찾은 것이 앞에 있다. */
  private readonly waiting = new Set<T>();
  private spent = 0;

  /** `create`와 `clock`은 시험이 바꿔 끼운다. */
  constructor(
    private readonly create = (key: string, look: number, worn: Worn) => new FigureSet(key, look, worn) as Held as T,
    private readonly clock: () => number = () => performance.now(),
  ) {}

  /**
   * `worn`은 든 무기와 낀 갑옷, 장신구. `urgent`면 그 자리에서 그린다.
   * 아니면 이번 프레임에 그릴 시간이 남았을 때만 그리고, 남지 않았으면 다음 프레임들에 그린다(`ready`).
   */
  hold(look: number, worn: Worn, urgent = false): T {
    const key = figureKey(look, worn);
    let set = this.sets.get(key);
    if (!set) {
      set = this.create(key, look, shownGear(worn));
      this.sets.set(key, set);
      this.waiting.add(set);
    }
    set.holders += 1;
    this.idle.delete(set);
    if (!set.ready && (urgent || this.spent < BUDGET_MS)) this.build(set);
    return set;
  }

  release(set: T): void {
    set.holders -= 1;
    if (set.holders > 0 || this.sets.get(set.key) !== set) return;
    if (!set.ready) {
      // 그리기도 전에 떠난 사람의 것은 그릴 까닭이 없다.
      this.forget(set);
      return;
    }
    this.idle.add(set);
    if (this.idle.size > IDLE) this.forget(this.idle.values().next().value!);
  }

  /** 프레임마다 한 번 부른다. 밀린 그림을 시간이 되는 만큼 그린다. */
  tick(): void {
    this.spent = 0;
    for (const set of this.waiting) {
      if (this.spent >= BUDGET_MS) break;
      this.build(set);
    }
  }

  /** 지금 들고 있는 그림의 수. 쉬고 있는 것도 센다. */
  get size(): number {
    return this.sets.size;
  }

  /** 그려 둔 그림의 열쇠들. */
  keys(): string[] {
    return [...this.sets.values()].filter((set) => set.ready).map((set) => set.key);
  }

  private build(set: T): void {
    const from = this.clock();
    set.build();
    this.waiting.delete(set);
    this.spent += this.clock() - from;
  }

  private forget(set: T): void {
    this.sets.delete(set.key);
    this.idle.delete(set);
    this.waiting.delete(set);
    set.destroy();
  }
}
