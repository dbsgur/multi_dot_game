import { Container, Sprite, Texture } from 'pixi.js';
import type { Slam } from '../game/world';
import { reducesMotion } from './reduced-motion';
import { TILE_PX } from './viewport';

const EMBER = 0xd0594a;
const GOLD = 0xf9e294;
const BLINK_MS = 180;

/** 보스가 내려칠 자리. 안쪽부터 차올라 가장자리에 닿으면 떨어진다. */
export class SlamMarks {
  readonly view = new Container();
  private readonly marks: SlamMark[] = [];

  draw(slams: readonly Slam[], now: number): void {
    const shown = slams.filter(({ end }) => now < end);
    while (this.marks.length < shown.length) {
      const mark = new SlamMark();
      this.marks.push(mark);
      this.view.addChild(mark.view);
    }
    this.marks.forEach((mark, i) => mark.update(shown[i] ?? null, now));
  }
}

class SlamMark {
  readonly view = new Container();
  private readonly ground = box(EMBER);
  private readonly rising = box(EMBER);
  private readonly edges = [box(EMBER), box(EMBER), box(EMBER), box(EMBER)] as const;

  constructor() {
    this.view.addChild(this.ground, this.rising, ...this.edges);
  }

  update(slam: Slam | null, now: number): void {
    this.view.visible = slam !== null;
    if (!slam) return;
    const { x, y, radius, start, end } = slam;
    const size = (radius * 2 + 1) * TILE_PX;
    const filled = Math.round((size * (now - start)) / (end - start) / 2) * 2;
    this.view.position.set((x + 0.5) * TILE_PX, (y + 0.5) * TILE_PX);
    this.ground.setSize(size, size);
    this.ground.alpha = 0.28;
    this.rising.setSize(filled, filled);
    this.rising.alpha = 0.42;
    const lit = !reducesMotion() && Math.floor((now - start) / BLINK_MS) % 2 === 1;
    const [top, bottom, left, right] = this.edges;
    for (const edge of this.edges) edge.tint = lit ? GOLD : EMBER;
    top.setSize(size, 2);
    bottom.setSize(size, 2);
    left.setSize(2, size);
    right.setSize(2, size);
    top.position.set(0, 1 - size / 2);
    bottom.position.set(0, size / 2 - 1);
    left.position.set(1 - size / 2, 0);
    right.position.set(size / 2 - 1, 0);
  }
}

function box(color: number): Sprite {
  const sprite = new Sprite(Texture.WHITE);
  sprite.anchor.set(0.5);
  sprite.tint = color;
  return sprite;
}
