import { Rectangle } from 'pixi.js';

/** 옆 그림이 비치지 않게 띄우는 간격. */
const GAP = 2;

/** 크기가 정해진 그림들을 한 장에 차례로 놓을 자리와, 다 놓은 높이. */
export function shelve(
  sizes: readonly { readonly w: number; readonly h: number }[],
  width: number,
): { spots: Rectangle[]; height: number } {
  let [x, y, tall] = [0, 0, 0];
  const spots = sizes.map(({ w, h }) => {
    if (x + w > width) [x, y, tall] = [0, y + tall + GAP, 0];
    const spot = new Rectangle(x, y, w, h);
    x += w + GAP;
    tall = Math.max(tall, h);
    return spot;
  });
  return { spots, height: y + tall };
}
