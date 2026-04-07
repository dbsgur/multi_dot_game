import { expect } from '@playwright/test';
import { GLOW_TINTS } from '../src/game/gear-glow';
import { Slot } from '../src/net/protocol';
import { dots } from './support/dots';
import { open, start, test } from './support/mock-page';
import { entity } from './support/player';

const [ME, NEIGHBOR] = ['나그네', '이웃'];
const KATANA = 2;
const BRONZE_KATANA = 9;
const TOWN = { x: 128, y: 128 };

test('남이 든 강화한 무기는 처음부터 테두리가 그 수치의 색이고, 더 강화한 것을 들면 바로 바뀐다', async ({ browser, server }) => {
  server.addPlayer(NEIGHBOR, KATANA, TOWN.x + 3, TOWN.y);
  server.give(NEIGHBOR, BRONZE_KATANA, 3, Slot.Main);
  const page = await open(browser, server);
  await start(page, ME);
  expect(await entity(page, NEIGHBOR)).not.toBeNull();
  await expect.poll(() => dots(page, GLOW_TINTS.teal, 3)).toBeGreaterThan(5);
  expect(await dots(page, GLOW_TINTS.blue, 3)).toBe(0);
  // 강화하지 않은 내 무기에는 아무 색도 없다.
  expect(await dots(page, GLOW_TINTS.teal)).toBe(0);

  server.give(NEIGHBOR, BRONZE_KATANA, 4, Slot.Main);
  await expect.poll(() => dots(page, GLOW_TINTS.blue, 3)).toBeGreaterThan(5);
  expect(await dots(page, GLOW_TINTS.teal, 3)).toBe(0);
});

test('내 무기를 강화하면 나와 남의 화면에서 테두리의 색이 한 번에 한 단계씩 바뀐다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, ME);
  const other = await open(browser, server);
  await start(other, NEIGHBOR);
  server.warp(NEIGHBOR, TOWN.x + 3, TOWN.y);
  server.warp(ME, TOWN.x, TOWN.y);
  server.setMember(ME, { gold: 10_000 });
  const uid = server.give(ME, BRONZE_KATANA, 0, Slot.Main);
  await expect.poll(async () => (await entity(other, ME))?.shownX).toBe(TOWN.x);
  expect(await dots(page, GLOW_TINTS.gray)).toBe(0);

  // 처음 세 번은 꼭 성공한다.
  for (const color of ['gray', 'green', 'teal'] as const) {
    server.actAs(ME, { type: 'Enhance', uid });
    await expect.poll(() => dots(page, GLOW_TINTS[color]), color).toBeGreaterThan(5);
    await expect.poll(() => dots(other, GLOW_TINTS[color], -3), color).toBeGreaterThan(5);
  }
  expect(await dots(page, GLOW_TINTS.green)).toBe(0);
});

test('가방의 칸에도 강화 수치에 맞는 테두리와 오라가 보이고, 강화하지 않은 것에는 없다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, ME);
  const uids = [0, 3, 10, 55, 100, 800, 900, 999].map((plus) => [plus, server.give(ME, BRONZE_KATANA, plus)] as const);
  await page.keyboard.press('i');
  const marks = async (uid: number) => {
    const cell = page.locator(`.gear[data-uid="${uid}"]`);
    await expect(cell).toBeVisible();
    const names = (await cell.getAttribute('class'))!.split(' ').filter((name) => /^(edge|halo)-/.test(name));
    const edge = await cell.evaluate((element) => element.style.getPropertyValue('--edge'));
    return [...names, edge].join(' ');
  };
  const seen: Record<number, string> = {};
  for (const [plus, uid] of uids) seen[plus] = await marks(uid);
  expect(seen).toEqual({
    0: '',
    3: 'edge-teal #3fd8c4',
    10: 'edge-rainbow ',
    55: 'edge-rainbow ',
    100: 'edge-rainbow halo-gray ',
    800: 'edge-rainbow halo-rainbow ',
    900: 'edge-rainbow halo-black ',
    999: 'edge-rainbow halo-black halo-last ',
  });
  // 숫자의 색도 테두리를 따른다.
  const plus = page.locator(`.gear[data-uid="${uids[1]![1]}"] .gear-plus`);
  await expect(plus).toHaveCSS('color', 'rgb(63, 216, 196)');
});
