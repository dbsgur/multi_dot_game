import { type Page, expect } from '@playwright/test';
import { NO_BOONS } from '../src/game/rebirth';
import { Boon, Dir } from '../src/net/protocol';
import { TILE_PX, pickZoom } from '../src/render/viewport';
import { open, start, test } from './support/mock-page';
import { entity } from './support/player';

const [ME, NEIGHBOR] = ['나그네', '이웃'];
const KATANA = 2;
const TOWN = { x: 128, y: 128 };

const GOLD_LINE = 0xffd34d;
/** 불꽃의 가장자리. 비치지 않아 땅이 달라도 이 색이다. */
const SILVER_FLAME = 0x7f8cab;
const GREEN_FLAME = 0x27b850;
/** 검은 불꽃의 속. 땅이 조금 비쳐 맞는 점이 적다. */
const BLACK_FLAME = 0x0f0d13;

const reborn = (rebirths: number) => ({ powers: NO_BOONS.powers.with(KATANA - 1, rebirths) });

/** 내 자리에서 `dx`, `dy`칸 떨어진 사람의 둘레에 `color`에 가까운 점이 몇 개인지. */
async function dots(page: Page, color: number, dx = 0, dy = 0): Promise<number> {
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

test('환생하는 순간 나와 남의 화면에서 오라가 바뀌고, 쓰러져 있는 동안에는 보이지 않는다', async ({ browser, server }) => {
  const other = await open(browser, server);
  await start(other, NEIGHBOR);
  server.warp(NEIGHBOR, TOWN.x - 4, TOWN.y);
  Object.assign(server.newcomer, { level: 30, boons: reborn(39) });
  const page = await open(browser, server);
  await start(page, ME);
  const seen = [
    (color: number) => dots(page, color),
    (color: number) => dots(other, color, 4),
  ];
  for (const count of seen) {
    await expect.poll(() => count(GOLD_LINE)).toBeGreaterThan(40);
    expect(await count(SILVER_FLAME)).toBe(0);
  }

  server.actAs(ME, { type: 'Rebirth', boon: Boon.Power, weapon: KATANA });
  for (const count of seen) {
    await expect.poll(() => count(SILVER_FLAME)).toBeGreaterThan(40);
    await expect.poll(() => count(GOLD_LINE)).toBeGreaterThan(40);
  }

  const id = server.idOf(ME);
  server.broadcast({ type: 'Death', id });
  for (const count of seen) {
    await expect.poll(async () => (await count(SILVER_FLAME)) + (await count(GOLD_LINE))).toBe(0);
  }
  server.broadcast({ type: 'Teleport', id, ...TOWN });
  for (const count of seen) await expect.poll(() => count(SILVER_FLAME)).toBeGreaterThan(40);
});

test('남의 오라는 보이기 시작할 때부터 보이고, 걸어도 테두리가 따라간다', async ({ browser, server }) => {
  server.addPlayer(NEIGHBOR, KATANA, TOWN.x + 3, TOWN.y, { boons: reborn(200) });
  const page = await open(browser, server);
  await start(page, ME);
  expect((await entity(page, NEIGHBOR))?.tag).toBe(`환생200 ${NEIGHBOR}`);
  await expect.poll(() => dots(page, BLACK_FLAME, 3)).toBeGreaterThan(40);
  await expect.poll(() => dots(page, GOLD_LINE, 3)).toBeGreaterThan(40);

  for (let seq = 1; seq <= 3; seq++) server.actAs(NEIGHBOR, { type: 'Step', seq, dir: Dir.Down });
  await expect.poll(async () => (await entity(page, NEIGHBOR))?.shownY).toBe(TOWN.y + 3);
  await expect.poll(() => dots(page, GOLD_LINE, 3, 3)).toBeGreaterThan(40);
  expect(await dots(page, GOLD_LINE, 3, -1)).toBe(0);
});

test('오라의 그림은 필요한 것만 받는다. 내 다음 오라는 미리 받는다', async ({ browser, server }) => {
  Object.assign(server.newcomer, { level: 30, boons: reborn(43) });
  const page = await open(browser, server);
  const asked: string[] = [];
  page.on('request', (request) => {
    const name = /\/art\/aura\/(\w+)\.png$/.exec(request.url())?.[1];
    if (name) asked.push(name);
  });
  await start(page, ME);
  await expect.poll(() => dots(page, SILVER_FLAME)).toBeGreaterThan(40);
  expect(asked).toEqual(['gray']);

  server.setMember(ME, { boons: reborn(44) });
  await expect.poll(() => asked).toEqual(['gray', 'green']);
  expect(await dots(page, GREEN_FLAME)).toBe(0);
  server.setMember(ME, { boons: reborn(45) });
  await expect.poll(() => dots(page, GREEN_FLAME)).toBeGreaterThan(40);
  expect(asked).toEqual(['gray', 'green']);
});

test('남이 다음 오라로 넘어가면 새 그림을 다 받을 때까지 앞선 오라가 남는다', async ({ browser, server }) => {
  const id = server.addPlayer(NEIGHBOR, KATANA, TOWN.x + 3, TOWN.y, { boons: reborn(299) });
  const page = await open(browser, server);
  let release!: () => void;
  const released = new Promise<void>((resolve) => (release = resolve));
  await page.route('**/art/aura/black_125.png', async (route) => {
    await released;
    await route.continue();
  });
  await start(page, ME);
  await expect.poll(() => dots(page, BLACK_FLAME, 3)).toBeGreaterThan(40);
  const small = await dots(page, BLACK_FLAME, 3);

  server.broadcast({ type: 'Reborn', id, rebirths: 300, step_ms: 200 });
  await expect.poll(async () => (await entity(page, NEIGHBOR))?.tag).toBe(`환생300 ${NEIGHBOR}`);
  await expect.poll(() => dots(page, BLACK_FLAME, 3)).toBeGreaterThan(40);
  release();
  await expect.poll(() => dots(page, BLACK_FLAME, 3)).toBeGreaterThan(small * 1.2);
});
