import type { Worn } from '../game/worn';
import { BODY, type Pose, drawFigure } from '../render/figure';
import { h } from './dom';

/** 잘라 그릴 곳. 몸(16×24)의 왼쪽 위에서 잰다. */
interface Crop {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** 머리만 보이게 자른 곳. 머리는 몸의 위쪽 열네 줄이다. */
export const HEAD: Crop = { x: 0, y: 0, w: BODY.w, h: 14 };

/**
 * `look`의 모습이 `worn`을 끼고 든 그림을 `zoom`배로 그린 새 캔버스.
 * 사람 그림은 아틀라스에 없어 `drawIcon` 대신 이것을 쓴다.
 */
export function drawPerson(
  look: number,
  worn: Worn,
  zoom: number,
  className: string,
  pose: Pose = 'down/0',
  crop?: Crop,
): HTMLCanvasElement {
  const canvas = h('canvas', { className, attrs: { 'aria-hidden': 'true' } });
  paintPerson(canvas, look, worn, zoom, pose, crop);
  return canvas;
}

/**
 * 이미 있는 캔버스에 다시 그린다.
 * 자르지 않으면 망토나 날개처럼 몸 밖으로 나간 것까지 그리되, 자리는 몸의 크기만큼만 차지하게 한다.
 * 무엇을 끼든 둘레의 배치가 움직이지 않고, 넘치는 것은 이웃 위에 겹쳐 보인다.
 */
export function paintPerson(
  canvas: HTMLCanvasElement,
  look: number,
  worn: Worn,
  zoom: number,
  pose: Pose = 'down/0',
  crop?: Crop,
): void {
  const { w, h: height, anchorX, anchorY, data } = drawFigure(look, worn).get(pose);
  // 그림 안에서 몸의 왼쪽 위가 놓인 곳.
  const left = Math.round(anchorX * w - BODY.w / 2);
  const top = Math.round(anchorY * height) - BODY.h;
  const from = crop
    ? { x: left + crop.x, y: top + crop.y, w: crop.w, h: crop.h }
    : { x: 0, y: 0, w, h: height };
  // 같은 크기여도 다시 매기면 지워진다.
  canvas.width = from.w * zoom;
  canvas.height = from.h * zoom;
  const over = crop
    ? [0, 0, 0, 0]
    : [top, w - left - BODY.w, height - top - BODY.h, left].map((px) => (px > 0 ? -px * zoom : 0));
  const margin = over.some((px) => px !== 0) ? over.map((px) => `${px}px`).join(' ') : '';
  if (canvas.style.margin !== margin) canvas.style.margin = margin;
  const whole = document.createElement('canvas');
  whole.width = w;
  whole.height = height;
  whole.getContext('2d')!.putImageData(new ImageData(data, w, height), 0, 0);
  const ctx = canvas.getContext('2d')!;
  ctx.imageSmoothingEnabled = false;
  // 그림 밖을 가리키는 곳은 비어 있다.
  ctx.drawImage(whole, from.x, from.y, from.w, from.h, 0, 0, canvas.width, canvas.height);
}
