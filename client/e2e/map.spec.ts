import { type Page, expect } from '@playwright/test';
import { MAP } from '../src/game/map';
import { ZONES } from '../src/game/zones';
import { open, start, test } from './support/mock-page';
import { self } from './support/player';
import { map } from './support/walker';

const NAME = '나그네';
const bigMap = (page: Page) => page.getByRole('dialog', { name: '지도' });
const openButton = (page: Page) => page.getByRole('button', { name: '큰 지도' });
const zoneOf = (key: string) => ZONES.find((zone) => zone.key === key)!;

/** 작은 지도에서 왼쪽 위가 (`x`, `y`)인 네모의 색. */
function minimapColors(page: Page, x: number, y: number, size: number): Promise<string[]> {
  return page.locator('.minimap canvas').evaluate((canvas: HTMLCanvasElement, area) => {
    const { data } = canvas.getContext('2d')!.getImageData(...area);
    const hex = (at: number) => data[at]!.toString(16).padStart(2, '0');
    return Array.from({ length: data.length / 4 }, (_, i) => `#${hex(i * 4)}${hex(i * 4 + 1)}${hex(i * 4 + 2)}`);
  }, [x, y, size, size] as const);
}

test.describe('작은 지도', () => {
  test('내 둘레를 칸마다 그 땅의 색으로 칠한다', async ({ browser, server }) => {
    Object.assign(server.spawn, { x: 160, y: 100 });
    const page = await open(browser, server);
    await start(page, NAME);
    // 구역의 테두리와 사람들의 점이 없는 강가. 내가 지도의 (64, 64)에 있다.
    const [left, top, size] = [186, 66, 32];
    const colors = Array.from({ length: size * size }, (_, i) => map.tile(left + (i % size), top + Math.floor(i / size))!.color);
    expect(new Set(colors).size).toBeGreaterThan(5);
    await expect.poll(() => minimapColors(page, left - 96, top - 36, size)).toEqual(colors);
  });

  test('맵의 귀퉁이에서도 나는 한가운데에 있고 맵 밖은 어둡다', async ({ browser, server }) => {
    Object.assign(server.spawn, { x: MAP.left, y: MAP.top });
    const page = await open(browser, server);
    await start(page, NAME);
    await expect.poll(() => minimapColors(page, 0, 0, 60)).toEqual(Array<string>(3600).fill('#1d1a26'));
    expect(await minimapColors(page, 63, 63, 2)).toEqual(Array<string>(4).fill('#f9e294'));
  });
});

test.describe('큰 지도', () => {
  test('M과 작은 지도로 여닫고, 다른 창과 함께 열리지 않으며, 열어 둔 채 걷는다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    await page.keyboard.press('m');
    await expect(bigMap(page)).toBeVisible();
    const from = await self(page);
    await page.keyboard.down('ArrowLeft');
    await expect.poll(async () => (await self(page)).x).toBeLessThan(from.x - 1);
    await page.keyboard.up('ArrowLeft');
    await page.keyboard.press('i');
    await expect(bigMap(page)).toBeHidden();
    await expect(page.getByRole('dialog', { name: '가방' })).toBeVisible();
    await page.keyboard.press('m');
    await expect(page.getByRole('dialog', { name: '가방' })).toBeHidden();
    await page.keyboard.press('m');
    await expect(bigMap(page)).toBeHidden();

    await openButton(page).click();
    await expect(bigMap(page)).toBeVisible();
    // 마우스로 연 뒤의 Space는 공격이다.
    await page.keyboard.press('Space');
    await expect(page.getByText('안전 구역에서는 공격할 수 없습니다.')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(bigMap(page)).toBeHidden();

    await openButton(page).focus();
    await page.keyboard.press('Enter');
    await expect(bigMap(page)).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(openButton(page)).toBeFocused();
  });

  test('사냥터마다 권하는 때를 적고, 내게 위험한 곳은 글로도 알린다', async ({ browser, server }) => {
    const page = await open(browser, server, { viewport: { width: 1280, height: 720 } });
    await start(page, NAME);
    await page.keyboard.press('m');
    const rows = bigMap(page).locator('.map-hunts li');
    await expect(rows).toHaveCount(ZONES.filter(({ safe }) => !safe).length);
    const bamboo = rows.filter({ hasText: '대숲' });
    const { rebirths } = zoneOf('east_1');
    await expect(rows.filter({ hasText: '초급 사냥터' })).toHaveText('초보자초급 사냥터1~10레벨');
    await expect(rows.filter({ hasText: '중급 사냥터' })).toContainText('위험');
    await expect(bamboo).toHaveText(`동양대숲위험환생 ${rebirths}`);
    server.setMember(NAME, { level: 20, boons: { speed: rebirths! } });
    await expect(bamboo).toHaveText(`동양대숲환생 ${rebirths}`);
    await expect(rows.filter({ hasText: '중급 사냥터' })).not.toContainText('위험');
    await expect(rows.filter({ hasText: '잠든 도시' })).toContainText('위험');
    // 갓 환생한 1레벨은 횟수를 채웠어도 몇 대에 쓰러진다.
    server.setMember(NAME, { level: 1 });
    await expect(bamboo).toContainText('위험');
    server.warp(NAME, 280, 0);
    await expect(bigMap(page).getByRole('img', { name: /지금 있는 곳은 동양 대숲/ })).toBeVisible();
  });

  for (const [width, height] of [
    [1920, 1080], [1440, 900], [1280, 720], [960, 600], [800, 600], [700, 800], [360, 740],
  ] as const) {
    test(`${width}x${height}: 지도 전체가 비율대로 들어가고 글자가 겹치거나 잘리지 않는다`, async ({ browser, server }) => {
      const page = await open(browser, server, { viewport: { width, height } });
      await start(page, NAME);
      await page.keyboard.press('m');
      const board = page.locator('.map-board');
      await expect(board).toBeInViewport({ ratio: 1 });
      const box = (await board.boundingBox())!;
      expect(box.width / box.height).toBeCloseTo(MAP.width / MAP.height, 1);
      if (width > 1400) {
        const hud = (await page.locator('.side').boundingBox())!;
        expect((await bigMap(page).boundingBox())!.x).toBeGreaterThanOrEqual(hud.x + hud.width);
      }
      const texts = await board.locator('.map-pin:visible').evaluateAll((pins) =>
        pins.flatMap((pin) => {
          // 좁으면 안전지대에는 글자 없이 누를 자리만 있다.
          if (getComputedStyle(pin).backgroundColor === 'rgba(0, 0, 0, 0)') return [];
          const { left, right, top, bottom } = pin.getBoundingClientRect();
          return [{ text: pin.textContent!, left, right, top, bottom }];
        }),
      );
      for (const land of ['동양', '서양', '천국', '극락', '서양지옥', '동양지옥', '우주']) {
        expect(texts.some(({ text }) => text.startsWith(land)), land).toBe(true);
      }
      for (const [i, a] of texts.entries()) {
        expect(a.left, a.text).toBeGreaterThanOrEqual(box.x);
        for (const b of texts.slice(i + 1)) {
          const over = Math.min(a.right, b.right) - Math.max(a.left, b.left);
          const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
          expect(Math.min(over, down), `${a.text} / ${b.text}`).toBeLessThanOrEqual(1);
        }
      }
      const cut = await page.locator('.map-side').evaluate((side) =>
        [...side.querySelectorAll('li, p, h3')].filter((el) => el.scrollWidth > el.clientWidth).map((el) => el.textContent),
      );
      expect(cut).toEqual([]);
      const last = page.locator('.map-legend');
      await last.scrollIntoViewIfNeeded();
      await expect(last).toBeInViewport({ ratio: 1 });
    });
  }
});

test('새 땅에 들어서면 땅과 구역의 이름, 권하는 환생 횟수를 띄운다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  const banner = page.locator('.banner');
  await expect(banner).toHaveText('초보자 마을안전 구역');
  server.warp(NAME, 280, 0);
  const { rebirths } = zoneOf('east_1');
  await expect(banner).toContainText(`동양 · 대숲환생 ${rebirths}번부터 권합니다. 지금은 0번입니다.`);
  await expect(banner).toContainText(/몬스터에게 (한 |\d)대만 맞아도 쓰러집니다\.$/);
  await expect(page.locator('.banner-danger')).toBeVisible();
  server.setMember(NAME, { boons: { speed: 1000 } });
  server.warp(NAME, 320, 0);
  await expect(banner).toHaveText(`옛 절터환생 ${zoneOf('east_2').rebirths}번부터`);
  await expect(page.locator('.banner-zone')).toBeVisible();
});

test('바깥 땅에서 쓰러지면 그 땅의 안전 구역에서 깨어난다고 알린다', async ({ browser, server }) => {
  Object.assign(server.spawn, { x: 280, y: 0 });
  const page = await open(browser, server);
  await start(page, NAME);
  server.send(NAME, { type: 'Death', id: server.idOf(NAME) });
  await expect(page.getByLabel('쓰러짐')).toContainText(/[123]초 뒤 동양 나루터에서 깨어납니다\./);
});
