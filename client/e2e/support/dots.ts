import type { Page } from '@playwright/test';
import { TILE_PX, pickZoom } from '../../src/render/viewport';

/** 내 자리에서 `dx`, `dy`칸 떨어진 사람의 둘레에 `color`에 가까운 점이 몇 개인지. */
export async function dots(page: Page, color: number, dx = 0, dy = 0): Promise<number> {
  const { width, height } = page.viewportSize()!;
  const zoom = pickZoom(width, height);
  const tile = TILE_PX * zoom;
  const [x, y] = [width / 2 + dx * tile, height / 2 + (dy + 0.5) * tile];
  const clip = { x: x - tile * 1.5, y: y - tile * 4, width: tile * 3, height: tile * 4.5 };
  const png = (await page.screenshot({ clip })).toString('base64');
  const count = await page.evaluate(
    async ([data, wanted]) => {
      const blob = await (await fetch(`data:image/png;base64,${data}`)).blob();
      const image = await createImageBitmap(blob);
      const ctx = new OffscreenCanvas(image.width, image.height).getContext('2d')!;
      ctx.drawImage(image, 0, 0);
      const pixels = ctx.getImageData(0, 0, image.width, image.height).data;
      let same = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const near = [16, 8, 0].every((shift, k) => Math.abs(pixels[i + k]! - ((wanted >> shift) & 0xff)) <= 3);
        if (near) same += 1;
      }
      return same;
    },
    [png, color] as const,
  );
  return count / zoom ** 2;
}
