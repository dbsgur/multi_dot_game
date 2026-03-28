import { Container, Graphics, Text, TextStyle } from 'pixi.js';

/** 이 글꼴은 12의 배수 크기에서만 픽셀이 고르다. */
export const FONT_FAMILY = 'Galmuri11';
const FONT_SIZE = 12;
const INK = 0x1d1a26;
const PAPER = 0xfbf5e3;

export type NameTone = 'self' | 'player' | 'admin' | 'npc' | 'monster' | 'risky' | 'deadly';

const nameStyle = (fill: number) =>
  new TextStyle({
    fontFamily: [FONT_FAMILY, 'sans-serif'],
    fontSize: FONT_SIZE,
    fill,
    // Pixi는 글자를 이 값의 절반만큼 밀어 그리므로, 홀수면 반 픽셀에 걸려 번진다.
    stroke: { color: INK, width: 4, join: 'round' },
  });

const NAME_STYLES: Record<NameTone, TextStyle> = {
  self: nameStyle(0xf9e294),
  player: nameStyle(PAPER),
  admin: nameStyle(0x92cfad),
  npc: nameStyle(0xe8b650),
  monster: nameStyle(0xf3b795),
  risky: nameStyle(0xf9e294),
  deadly: nameStyle(0xff5a4a),
};

const BUBBLE_STYLE = new TextStyle({
  fontFamily: [FONT_FAMILY, 'sans-serif'],
  fontSize: FONT_SIZE,
  lineHeight: 16,
  fill: INK,
  wordWrap: true,
  wordWrapWidth: 168,
  // 한글은 띄어쓰기 없이 길게 쓰는 일이 많다.
  breakWords: true,
});
const BUBBLE_PAD_X = 7;
const BUBBLE_PAD_Y = 5;

/** `resolution`은 화면의 실제 픽셀 비율. 글자를 실제 픽셀 크기로 구워야 번지지 않는다. */
export function createNameTag(name: string, tone: NameTone, resolution: number): Text {
  return new Text({ text: name, style: NAME_STYLES[tone], resolution });
}

export function paintNameTag(tag: Text, tone: NameTone): void {
  if (tag.style !== NAME_STYLES[tone]) tag.style = NAME_STYLES[tone];
}

/** 원점이 꼬리 끝인 말풍선. */
export function createBubble(message: string, resolution: number): Container {
  const text = new Text({ text: message, style: BUBBLE_STYLE, resolution });
  const width = Math.ceil(text.width) + BUBBLE_PAD_X * 2;
  const height = Math.ceil(text.height) + BUBBLE_PAD_Y * 2;
  const left = -Math.round(width / 2);
  const top = -height - 4;
  text.position.set(left + BUBBLE_PAD_X, top + BUBBLE_PAD_Y);

  const box = new Graphics();
  // 모서리를 한 단 깎은 픽셀 상자. 먼저 테두리를 깔고 안쪽을 덮는다.
  const notched = (inset: number, color: number) => {
    const x = left + inset;
    const y = top + inset;
    const w = width - inset * 2;
    const h = height - inset * 2;
    box.rect(x + 2, y, w - 4, h).rect(x, y + 2, w, h - 4).fill(color);
  };
  notched(-2, INK);
  notched(0, PAPER);
  box.rect(-4, -4, 8, 2).rect(-2, -2, 4, 2).fill(INK);
  box.rect(-2, -4, 4, 2).fill(PAPER);

  const bubble = new Container();
  bubble.addChild(box, text);
  return bubble;
}
