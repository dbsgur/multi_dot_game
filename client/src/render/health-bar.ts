import { Container, Sprite, Texture } from 'pixi.js';

const WIDTH = 28;
const HEIGHT = 4;
const BORDER = 1;
const INK = 0x1d1a26;
const EMPTY = 0x4b4557;

export const BAR_HEIGHT = HEIGHT + BORDER * 2;

/** 머리 위의 체력 막대. 원점은 위 가운데이고 단위는 CSS 픽셀이다. */
export class HealthBar {
  readonly view = new Container();
  private readonly fill: Sprite;

  constructor(color: number) {
    this.fill = box(-WIDTH / 2, BORDER, WIDTH, HEIGHT, color);
    this.view.addChild(
      box(-WIDTH / 2 - BORDER, 0, WIDTH + BORDER * 2, BAR_HEIGHT, INK),
      box(-WIDTH / 2, BORDER, WIDTH, HEIGHT, EMPTY),
      this.fill,
    );
  }

  set(hpPct: number): void {
    // 살아 있으면 조금이라도 남아 보이게 한다.
    this.fill.width = hpPct === 0 ? 0 : Math.max(1, Math.round((WIDTH * hpPct) / 100));
  }
}

function box(x: number, y: number, width: number, height: number, color: number): Sprite {
  const sprite = new Sprite(Texture.WHITE);
  sprite.position.set(x, y);
  sprite.setSize(width, height);
  sprite.tint = color;
  return sprite;
}
