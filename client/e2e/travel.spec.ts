import { type Page, expect } from '@playwright/test';
import { HOME_TOWN, SAFE_ZONES, type Zone, centerOf } from '../src/game/zones';
import { RejectCode } from '../src/net/protocol';
import type { FakeServer } from './support/fake-server';
import { open, start, test } from './support/mock-page';
import { join, self } from './support/player';
import { walk } from './support/walker';

const NAME = '나그네';
const [, EAST, WEST] = SAFE_ZONES as readonly Zone[] as readonly [Zone, Zone, Zone];
/** 초보자 마을과 동양의 안전지대. */
const TWO = 0b11;
/** 동쪽 문 밖의 길. */
const FIELD = { x: 160, y: 128 };

const bigMap = (page: Page) => page.getByRole('dialog', { name: '지도' });
const place = (page: Page, { name }: Zone) => bigMap(page).getByRole('button', { name: new RegExp(`^${name}`) });
const question = (page: Page) => bigMap(page).getByRole('group', { name: '바로 이동' });
const go = (page: Page) => question(page).getByRole('button', { name: '이동하기' });
const why = (page: Page) => bigMap(page).getByRole('status');
const travels = (server: FakeServer) => server.received.filter(({ type }) => type === 'Travel');
const spot = async (page: Page) => {
  const { x, y } = await self(page);
  return { x, y };
};

test('처음 닿은 안전 구역은 바로 갈 수 있다고 한 번 알리고, 지도에서 눌러 오간다', async ({ browser, server }) => {
  const page = await open(browser, server, { viewport: { width: 1280, height: 720 } });
  await start(page, NAME);
  await page.keyboard.press('m');
  await expect(place(page, EAST)).toHaveText(`${EAST.name}안 가 본 곳`);
  await expect(place(page, HOME_TOWN)).toHaveText(`${HOME_TOWN.name}지금 여기`);
  await page.keyboard.press('m');

  const advice = page.getByText('이제 지도(M)에서 여기로 바로 올 수 있습니다.');
  server.warp(NAME, centerOf(EAST).x, centerOf(EAST).y);
  await expect(advice).toBeVisible();
  await page.keyboard.press('m');
  await expect(place(page, EAST)).toHaveText(`${EAST.name}지금 여기`);
  await expect(place(page, HOME_TOWN)).toHaveText(`${HOME_TOWN.name}바로 이동`);
  // 지도 위의 이름을 눌러도 된다.
  await page.locator('.map-place button', { hasText: HOME_TOWN.name }).click();
  await expect(question(page)).toHaveText(/^초보자 마을로 바로 이동할까요\?/);
  expect(travels(server)).toEqual([]);
  await go(page).click();
  await expect(bigMap(page)).toBeHidden();
  await expect.poll(() => spot(page)).toEqual(centerOf(HOME_TOWN));
  // 방금 본 이름이라도 도착하면 다시 띄운다.
  await expect(page.locator('.banner')).toHaveText(`${HOME_TOWN.name}안전 구역`);
  expect(travels(server)).toEqual([{ type: 'Travel', zone: HOME_TOWN.id }]);

  await expect(advice).toBeHidden({ timeout: 12_000 });
  server.warp(NAME, centerOf(EAST).x, centerOf(EAST).y);
  await expect.poll(() => spot(page)).toEqual(centerOf(EAST));
  await page.waitForTimeout(500);
  await expect(advice).toBeHidden();
});

test('자판만으로 고르고, 그만두고, 이동한다', async ({ browser, server }) => {
  server.newcomer.visited = TWO;
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('m');
  await expect(bigMap(page)).toBeFocused();
  // 닫기 단추, 초보자 마을, 동양 나루터의 차례다. 지도 위의 이름에는 멈추지 않는다.
  for (let i = 0; i < 3; i++) await page.keyboard.press('Tab');
  await expect(place(page, EAST)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(go(page)).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(question(page)).toBeHidden();
  await expect(place(page, EAST)).toBeFocused();
  expect(travels(server)).toEqual([]);

  await page.keyboard.press('Space');
  await page.keyboard.press('Space');
  await expect(bigMap(page)).toBeHidden();
  await expect.poll(() => spot(page)).toEqual(centerOf(EAST));
  // 창이 닫힌 뒤에는 바로 걷는다.
  await page.keyboard.down('ArrowLeft');
  await expect.poll(async () => (await self(page)).x).toBeLessThan(centerOf(EAST).x);
  await page.keyboard.up('ArrowLeft');
});

test('못 가는 까닭을 그 자리에서 말하고 보내지 않는다', async ({ browser, server }) => {
  server.newcomer.visited = TWO;
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('m');
  await place(page, HOME_TOWN).click();
  await expect(why(page)).toHaveText(`${HOME_TOWN.name}: 지금 있는 곳입니다.`);
  await place(page, WEST).click();
  await expect(why(page)).toContainText(`${WEST.name}: 아직 가 보지 않았습니다.`);

  await place(page, EAST).click();
  await expect(why(page)).toBeHidden();
  await expect(question(page)).toBeVisible();
  // 묻는 사이에 마을을 벗어났다.
  server.warp(NAME, FIELD.x, FIELD.y);
  await expect(question(page)).toBeHidden();
  await expect(why(page)).toHaveText('안전 구역 안에서만 바로 이동할 수 있습니다.');
  await expect(place(page, EAST)).toHaveText(`${EAST.name}가 본 곳`);
  await place(page, EAST).click();
  await expect(why(page)).toHaveText(`${EAST.name}: 안전 구역 안에서만 바로 이동할 수 있습니다.`);
  // 갈 수 있게 되면 옛말을 남기지 않는다.
  server.warp(NAME, centerOf(HOME_TOWN).x, centerOf(HOME_TOWN).y);
  await expect(place(page, EAST)).toHaveText(`${EAST.name}바로 이동`);
  await expect(why(page)).toBeHidden();
  expect(travels(server)).toEqual([]);
});

test('서버가 거절하면 까닭을 말하고, 다시 고를 수 있다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  const member = server.members.get(server.idOf(NAME))!;
  const ask = async (zone: Zone) => {
    await place(page, zone).click();
    await go(page).click();
  };
  // 화면만 가 본 줄 안다.
  server.send(NAME, { type: 'Visited', zones: TWO });
  await page.keyboard.press('m');
  await expect(place(page, EAST)).toHaveText(`${EAST.name}바로 이동`);
  await ask(EAST);
  await expect(why(page)).toContainText('아직 가 보지 않았습니다.');

  member.visited = TWO;
  member.x = FIELD.x;
  await go(page).click();
  await expect(why(page)).toHaveText('안전 구역 안에서만 바로 이동할 수 있습니다.');

  member.x = centerOf(HOME_TOWN).x;
  await go(page).click();
  await expect(bigMap(page)).toBeHidden();
  await page.keyboard.press('m');
  await ask(HOME_TOWN);
  await expect(why(page)).toHaveText('방금 이동했습니다. 3초 뒤에 다시 갈 수 있습니다.');
  await page.waitForTimeout(3000);
  await go(page).click();
  await expect(bigMap(page)).toBeHidden();
  await expect.poll(() => spot(page)).toEqual(centerOf(HOME_TOWN));
  expect(travels(server)).toHaveLength(5);
});

test('답을 기다리는 동안 창을 바꾸거나 쓰러지거나 끊겨도 멈추지 않는다', async ({ browser, server }) => {
  server.newcomer.visited = TWO;
  const page = await open(browser, server);
  await start(page, NAME);
  const member = server.members.get(server.idOf(NAME))!;
  // 쓰러진 사람에게는 답하지 않는다.
  const hush = () => (member.revivesAt = Infinity);
  const notice = page.locator('.notice');

  await page.keyboard.press('m');
  await place(page, EAST).click();
  hush();
  await go(page).click();
  await expect(question(page).getByRole('button', { name: '이동하는 중' })).toBeVisible();
  await page.keyboard.press('i');
  await expect(page.getByRole('dialog', { name: '가방' })).toBeVisible();
  server.send(NAME, { type: 'Reject', code: RejectCode.Cooldown });
  await expect(notice).toHaveText('방금 이동했습니다. 3초 뒤에 다시 갈 수 있습니다.');
  await expect(page.getByRole('dialog', { name: '가방' }).getByRole('status')).toBeHidden();

  await page.keyboard.press('m');
  await expect(question(page)).toBeHidden();
  await place(page, EAST).click();
  await go(page).click();
  server.send(NAME, { type: 'Death', id: member.id });
  await expect(question(page)).toBeHidden();
  await expect(why(page)).toHaveText('쓰러져 있는 동안에는 이동할 수 없습니다.');
  await page.keyboard.press('m');

  // 다시 접속하면 처음부터 고른다.
  member.revivesAt = null;
  server.dropAll();
  await expect.poll(() => [...server.members.values()].some(({ name }) => name === NAME), { timeout: 10_000 }).toBe(true);
  await page.keyboard.press('m');
  await expect(place(page, EAST)).toHaveText(`${EAST.name}바로 이동`);
  await place(page, EAST).click();
  await go(page).click();
  await expect.poll(() => spot(page)).toEqual(centerOf(EAST));
});

test('진짜 서버에서도 가 본 곳을 받고, 마을 밖에서는 못 간다고 말한다', async ({ browser }) => {
  const page = await join(browser, `지${Date.now().toString(36).slice(-5)}`);
  await page.keyboard.press('m');
  await expect(place(page, HOME_TOWN)).toHaveText(`${HOME_TOWN.name}지금 여기`);
  await expect(place(page, EAST)).toHaveText(`${EAST.name}안 가 본 곳`);
  // 창을 열어 둔 채 동쪽 문으로 나간다.
  await walk(page, async ({ x }) => (x < FIELD.x ? FIELD : null));
  await expect(place(page, HOME_TOWN)).toHaveText(`${HOME_TOWN.name}가 본 곳`);
  await place(page, HOME_TOWN).click();
  await expect(why(page)).toHaveText(`${HOME_TOWN.name}: 안전 구역 안에서만 바로 이동할 수 있습니다.`);
  await page.context().close();
});
