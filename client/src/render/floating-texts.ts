import { BitmapFontManager, BitmapText, type Container, type Text } from 'pixi.js';
import type { FloatingText, NumberTone } from '../game/effects';
import type { World } from '../game/world';
import { FONT_FAMILY, createNameTag } from './labels';
import { reducesMotion } from './reduced-motion';
import type { Camera } from './viewport';

const INK = 0x1d1a26;
const CHARS = '0123456789+-! 경험치골드도움막음';
/** 옆으로 비키는 거리. 글자 크기의 배수. */
const LANE_SPREAD = 1.5;
/** 전체 시간 중 이만큼 지나면 흐려지기 시작한다. */
const FADE_FROM = 0.7;
/** 숫자와 이름 사이. CSS 픽셀. */
const NAME_GAP = 4;

interface Look {
  size: number;
  fill: number;
  /** 발에서 위로 얼마나 떨어진 곳에서 시작하는지. 그림 픽셀. */
  lift: number;
  /** 떠오르는 거리. 음수면 가라앉는다. CSS 픽셀. */
  rise: number;
}

// 색을 구별하기 어려워도 부호, 크기, 움직이는 방향으로 알아볼 수 있게 한다.
const LOOKS: Readonly<Record<NumberTone, Look>> = {
  dealt: { size: 24, fill: 0xfbf5e3, lift: 16, rise: 24 },
  strong: { size: 24, fill: 0xf9e294, lift: 16, rise: 30 },
  swept: { size: 12, fill: 0xf9e294, lift: 16, rise: 26 },
  taken: { size: 24, fill: 0xe8705c, lift: 10, rise: -22 },
  healed: { size: 24, fill: 0x92cfad, lift: 24, rise: 28 },
  ticked: { size: 12, fill: 0xe08d64, lift: 22, rise: 18 },
  blocked: { size: 12, fill: 0xaecdd1, lift: 24, rise: 20 },
  gained: { size: 12, fill: 0xe8b650, lift: 44, rise: 26 },
};

interface Label {
  view: BitmapText;
  tone: NumberTone;
  width: number;
  /** 숫자 옆의 이름. 사람마다 달라 돌려 쓰지 않는다. */
  by: Text | null;
}

/** 떠오르는 글자들. 글자 그림은 미리 구워 두고, 만든 객체는 돌려 쓴다. */
export class FloatingTexts {
  private readonly shown = new Map<FloatingText, Label>();
  private readonly free = new Map<NumberTone, Label[]>();
  private pixelRatio = 1;

  constructor(private readonly parent: Container) {}

  /** 글자를 화면의 실제 픽셀 크기로 다시 굽는다. */
  bake(pixelRatio: number): void {
    this.pixelRatio = pixelRatio;
    const labels = [...this.shown.values(), ...[...this.free.values()].flat()];
    for (const { view, by } of labels) {
      view.destroy();
      by?.destroy();
    }
    this.shown.clear();
    for (const [tone, { size, fill }] of Object.entries(LOOKS)) {
      const name = fontName(tone as NumberTone);
      if (this.free.has(tone as NumberTone)) BitmapFontManager.uninstall(name);
      this.free.set(tone as NumberTone, []);
      BitmapFontManager.install({
        name,
        style: {
          fontFamily: [FONT_FAMILY, 'sans-serif'],
          fontSize: size,
          fill,
          stroke: { color: INK, width: 4, join: 'round' },
        },
        chars: CHARS,
        resolution: pixelRatio,
        skipKerning: true,
        textureStyle: { scaleMode: 'nearest' },
      });
    }
  }

  draw(world: World | null, camera: Camera, now: number): void {
    for (const item of world?.effects.texts ?? []) {
      if (now >= item.start && now < item.end) this.place(item, camera, now);
    }
    for (const [item, label] of this.shown) {
      if (now < item.end && world?.effects.texts.includes(item)) continue;
      label.view.visible = false;
      label.by?.destroy();
      label.by = null;
      this.free.get(label.tone)!.push(label);
      this.shown.delete(item);
    }
  }

  private place(item: FloatingText, camera: Camera, now: number): void {
    const label = this.shown.get(item) ?? this.take(item);
    const { pixelRatio } = this;
    const { size, lift, rise } = LOOKS[item.tone];
    const t = (now - item.start) / (item.end - item.start);
    const moved = reducesMotion() ? rise / 2 : rise * (1 - (1 - t) ** 2);
    const alone = item.tone === 'gained' || item.by !== null;
    const lane = alone ? 0 : (item.lane - 1) * size * LANE_SPREAD;
    const x = camera.originX + camera.footX(item.x) + lane * pixelRatio;
    const y = camera.originY + camera.footY(item.y) - lift * camera.zoom - moved * pixelRatio;
    const left = Math.round(x - (label.width * pixelRatio) / 2) / pixelRatio;
    const top = Math.round(y) / pixelRatio;
    label.view.position.set(left, top);
    label.view.alpha = t < FADE_FROM ? 1 : (1 - t) / (1 - FADE_FROM);
    if (!label.by) return;
    label.by.position.set(left + label.width + NAME_GAP, top + (size - label.by.height) / 2 + NAME_GAP);
    label.by.alpha = label.view.alpha;
  }

  private take(item: FloatingText): Label {
    const { tone, text } = item;
    let label = this.free.get(tone)!.pop();
    if (label) label.view.text = text;
    else {
      const style = { fontFamily: fontName(tone), fontSize: LOOKS[tone].size };
      label = { view: new BitmapText({ text, style }), tone, width: 0, by: null };
      this.parent.addChild(label.view);
    }
    label.width = label.view.width;
    label.view.visible = true;
    if (item.by !== null) {
      label.by = createNameTag(item.by, 'player', this.pixelRatio);
      this.parent.addChild(label.by);
    }
    this.shown.set(item, label);
    return label;
  }
}

function fontName(tone: NumberTone): string {
  return `number-${tone}`;
}
