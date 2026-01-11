import { type Page, expect, test } from '@playwright/test';
import { entity, join, say, self } from './support/player';

const MOVES = [
  { key: 'ArrowRight', dx: 1, dy: 0 },
  { key: 'ArrowLeft', dx: -1, dy: 0 },
  { key: 'ArrowDown', dx: 0, dy: 1 },
  { key: 'ArrowUp', dx: 0, dy: -1 },
];

/** 나온 자리에 따라 막힌 방향이 있으므로 한 칸이라도 걸리는 쪽으로 걷는다. */
async function walkSomewhere(page: Page): Promise<void> {
  const from = await self(page);
  for (const { key, dx, dy } of MOVES) {
    await page.keyboard.down(key);
    await page.waitForTimeout(1000);
    await page.keyboard.up(key);
    const { x, y } = await self(page);
    if ((x - from.x) * dx + (y - from.y) * dy >= 2) return;
  }
  throw new Error('어느 쪽으로도 걷지 못했다');
}

for (const [transport, query] of [
  ['webtransport', '&transport=wt'],
  ['websocket', '&transport=ws'],
] as const) {
  test(`${transport}: 두 사람이 서로의 움직임과 말을 본다`, async ({ browser }) => {
    const tag = Date.now().toString(36).slice(-5);
    const [mover, watcher] = [`가${tag}`, `나${tag}`];
    const first = await join(browser, mover, query);
    const second = await join(browser, watcher, query);
    expect(await first.evaluate(() => window.__game!.transport)).toBe(transport);
    expect(await second.evaluate(() => window.__game!.transport)).toBe(transport);

    await expect.poll(() => entity(second, mover)).not.toBeNull();
    await expect.poll(() => entity(first, watcher)).not.toBeNull();

    await walkSomewhere(first);
    // 보낸 걸음을 서버가 모두 처리한 뒤의 위치끼리 비교한다.
    await first.waitForTimeout(1500);
    const { x, y } = await self(first);
    await expect.poll(() => entity(second, mover)).toMatchObject({ x, y, shownX: x, shownY: y });

    await say(first, '안녕하세요');
    await expect(second.getByRole('log')).toContainText(`${mover} 안녕하세요`);
    await say(second, '반갑습니다');
    await expect(first.getByRole('log')).toContainText(`${watcher} 반갑습니다`);

    await first.context().close();
    await expect.poll(() => entity(second, mover), { timeout: 15_000 }).toBeNull();
    await second.context().close();
  });
}

test('새로고침하면 같은 캐릭터로 이어서 한다', async ({ browser }) => {
  const name = `다${Date.now().toString(36).slice(-5)}`;
  const page = await join(browser, name);
  await walkSomewhere(page);
  await page.waitForTimeout(1500);
  const before = await self(page);
  await page.reload();
  await page.getByRole('button', { name: '이어하기' }).click();
  await expect.poll(() => page.evaluate(() => window.__game?.self)).toMatchObject({
    name,
    x: before.x,
    y: before.y,
  });
  await page.context().close();
});
