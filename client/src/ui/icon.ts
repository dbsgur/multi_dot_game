import type { Sheet } from '../render/sheet';
import { h } from './dom';

/** 스프라이트 시트에서 그림 한 장을 떼어 `zoom`배로 그린다. */
export function drawIcon(sheet: Sheet, name: string, zoom: number, className: string) {
  const { x, y, w, h: height } = sheet.frame(name);
  const canvas = h('canvas', {
    className,
    width: w * zoom,
    height: height * zoom,
    attrs: { 'aria-hidden': 'true' },
  });
  const ctx = canvas.getContext('2d')!;
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(sheet.canvas, x, y, w, height, 0, 0, canvas.width, canvas.height);
  return canvas;
}
