import { type Locator, type Page, expect } from '@playwright/test';
import { kindOf } from '../src/game/data';
import { starterGear } from '../src/game/worn';
import { LOOK_FIELDS, type LookParts, describeLook, packLook, unpackLook } from '../src/game/look';
import { Slot } from '../src/net/protocol';
import { figureKey } from '../src/render/figure';
import { open, start, test } from './support/mock-page';
import { entity, self } from './support/player';

const [ME, NEIGHBOR] = ['나그네', '이웃'];
const KATANA = 2;
const BRONZE_KATANA = 9;
/** 무명옷과 도토리 목걸이. */
const [ARMOR, ACCESSORY] = [55, 61];
const TOWN = { x: 128, y: 128 };

/** 목록마다 마지막 것. 목록이 늘거나 줄어도 맞는다. */
const LAST = Object.fromEntries(LOOK_FIELDS.map(({ key, options }) => [key, options.length - 1])) as unknown as LookParts;
const FIRST = unpackLook(0);

const group = (root: Page | Locator, name: string) => root.getByRole('group', { name, exact: true });
const option = (root: Page | Locator, name: string, at: number) => group(root, name).getByRole('button').nth(at);
const shown = (root: Page | Locator) => root.getByRole('img', { name: /^고른 겉모습/ });
const saved = (page: Page) =>
  page.evaluate(() => JSON.parse(localStorage.getItem('character') ?? 'null') as { look: number | null });
const lookWindow = (page: Page) => page.getByRole('dialog', { name: '겉모습' });

/** 줄마다 `parts`의 것을 누른다. */
async function choose(root: Page | Locator, parts: LookParts): Promise<void> {
  for (const { key, name } of LOOK_FIELDS) {
    await option(root, name, parts[key]).click();
    await expect(option(root, name, parts[key])).toHaveAttribute('aria-pressed', 'true');
  }
  await expect(shown(root)).toHaveAccessibleName(`고른 겉모습: ${describeLook(packLook(parts))}`);
}

/** 줄마다 하나씩만 눌려 있고, 그것이 곧 보이는 모습이다. */
async function pressed(root: Page | Locator): Promise<number> {
  const parts = { ...FIRST };
  for (const { key, name, options } of LOOK_FIELDS) {
    const buttons = group(root, name).getByRole('button');
    await expect(buttons).toHaveCount(options.length);
    const states = await buttons.evaluateAll((all) => all.map((button) => button.getAttribute('aria-pressed')));
    expect(states.filter((state) => state === 'true'), name).toHaveLength(1);
    parts[key] = states.indexOf('true');
  }
  return packLook(parts);
}

test('고른 모습으로 들어가고, 무기를 바꿔 들어도 같은 사람이다', async ({ browser, server }) => {
  const neighbor = packLook({ ...FIRST, race: LAST.race, hair: 1 });
  server.addPlayer(NEIGHBOR, KATANA, TOWN.x + 3, TOWN.y, { look: neighbor });
  const page = await open(browser, server, { viewport: { width: 1280, height: 720 } });
  await choose(page, LAST);
  const look = packLook(LAST);
  await start(page, ME, '지팡이');
  expect(server.api.accounts).toMatchObject([{ name: ME, look }]);
  expect(await saved(page)).toMatchObject({ look });

  const staff = starterGear(kindOf((await self(page)).weapon));
  expect(await self(page)).toMatchObject({ look, weapon: staff.weapon });
  await expect.poll(async () => (await self(page)).figure).toBe(figureKey(look, staff));
  // 남은 그 사람이 고른 모습으로 보인다.
  await expect.poll(() => entity(page, NEIGHBOR)).toMatchObject({
    look: neighbor,
    figure: figureKey(neighbor, starterGear(KATANA)),
  });

  server.give(ME, BRONZE_KATANA, 0, Slot.Main);
  const katana = { ...staff, weapon: BRONZE_KATANA };
  await expect.poll(async () => (await self(page)).figure).toBe(figureKey(look, katana));
  expect(figureKey(look, katana)).not.toBe(figureKey(look, staff));
  expect(await self(page)).toMatchObject({ look, weapon: BRONZE_KATANA });
  // 처음 화면의 그림에 쓰려고 적어 두는 것도 모습은 그대로고 무기만 바뀐다.
  await expect.poll(() => saved(page)).toMatchObject({ look, weapon: kindOf(BRONZE_KATANA), worn: katana });

  // 다시 들어와도 그 모습이다.
  await page.reload();
  await page.getByRole('button', { name: '이어하기' }).click();
  await expect.poll(() => page.evaluate(() => window.__game?.self?.look)).toBe(look);
});

test('모습을 고르지 않으면 무작위로 정해진 것이 그대로 쓰인다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const first = await pressed(page);
  await expect(shown(page)).toHaveAccessibleName(`고른 겉모습: ${describeLook(first)}`);

  // 무작위 단추는 줄마다 하나씩 다시 고른다. 같은 것이 거듭 나올 일은 없다고 보아도 된다.
  const looks = new Set([first]);
  for (let i = 0; i < 3; i++) {
    await page.getByRole('button', { name: '무작위' }).click();
    looks.add(await pressed(page));
  }
  expect(looks.size).toBeGreaterThan(1);
  const look = await pressed(page);
  await start(page, ME);
  expect(server.api.accounts).toMatchObject([{ look }]);
  expect(await self(page)).toMatchObject({ look });
});

test('자판만으로 모습을 고르고, 무기 그림도 그 모습을 따른다', async ({ browser, server }) => {
  const page = await open(browser, server, { viewport: { width: 1280, height: 720 } });
  await choose(page, FIRST);
  await expect(page.getByRole('radio', { name: /^카타나/ })).toBeVisible();
  await page.getByLabel('닉네임').fill(ME);
  // 닉네임 다음이 모습이다. 인종의 첫 단추에서 Tab으로 옮기고 Space나 Enter로 고른다.
  await page.keyboard.press('Tab');
  await expect(option(page, '인종', 0)).toBeFocused();
  for (let i = 0; i < LAST.race; i++) await page.keyboard.press('Tab');
  await page.keyboard.press('Space');
  await expect(option(page, '인종', LAST.race)).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Tab');
  await expect(option(page, '성별', 0)).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  // 단추에서 누른 Enter는 고르기만 하고 시작하지 않는다.
  await expect(option(page, '성별', 1)).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByLabel('닉네임')).toBeVisible();
  const look = packLook({ ...FIRST, race: LAST.race, sex: 1 });
  expect(await pressed(page)).toBe(look);

  await page.getByLabel('닉네임').press('Enter');
  await expect.poll(() => page.evaluate(() => window.__game?.self?.look)).toBe(look);
});

test('게임 안에서 모습을 바꾸면 나와 남의 화면에서 바뀌고, 곧바로 또 바꾸면 까닭을 알려 준다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await choose(page, FIRST);
  await start(page, ME);
  const other = await open(browser, server);
  await start(other, NEIGHBOR);
  server.warp(NEIGHBOR, TOWN.x + 3, TOWN.y);
  server.warp(ME, TOWN.x, TOWN.y);
  await expect.poll(async () => (await entity(other, ME))?.look).toBe(0);
  const katana = starterGear(kindOf((await self(page)).weapon));

  await page.getByRole('button', { name: '겉모습', exact: true }).click();
  const window = lookWindow(page);
  const apply = window.locator('[data-key="apply"]');
  await expect(window).toBeVisible();
  expect(await pressed(window)).toBe(0);
  await expect(apply).toBeDisabled();
  await expect(apply).toHaveText('지금 겉모습입니다');

  await choose(window, LAST);
  const look = packLook(LAST);
  // 고르기만 해서는 바뀌지 않는다.
  expect(await self(page)).toMatchObject({ look: 0 });
  await apply.click();
  await expect(window.getByRole('status')).toHaveText('겉모습을 바꿨습니다.');
  await expect.poll(() => self(page)).toMatchObject({ look, figure: figureKey(look, katana) });
  await expect.poll(() => entity(other, ME)).toMatchObject({ look, figure: figureKey(look, katana) });
  expect(await saved(page)).toMatchObject({ look });
  await expect(apply).toBeDisabled();

  // 1초 안에는 다시 바꿀 수 없다. 고른 것은 그대로 남아 조금 뒤에 다시 누르면 된다.
  await option(window, '성별', 0).click();
  await apply.click();
  await expect(window.getByRole('status')).toHaveText('방금 바꿨습니다. 잠시 뒤에 다시 눌러 주세요.');
  expect(await self(page)).toMatchObject({ look });
  const next = packLook({ ...LAST, sex: 0 });
  await expect(async () => {
    if ((await self(page)).look !== next) await apply.click({ timeout: 500 });
    expect((await self(page)).look).toBe(next);
  }).toPass();
  await expect.poll(async () => (await entity(other, ME))?.look).toBe(next);
});

test('갑옷과 장신구를 끼면 나와 남의 화면에서 그림이 바뀌고, 벗으면 돌아온다', async ({ browser, server }) => {
  const look = packLook({ ...FIRST, hair: LAST.hair });
  // 처음부터 끼고 있던 것은 보일 때부터 그려진다.
  server.addPlayer(NEIGHBOR, KATANA, TOWN.x + 3, TOWN.y, { look });
  server.give(NEIGHBOR, ARMOR, 0, Slot.Armor);
  const page = await open(browser, server);
  await choose(page, FIRST);
  await start(page, ME);
  const other = await open(browser, server);
  await start(other, '길손');
  server.warp('길손', TOWN.x - 3, TOWN.y);
  server.warp(ME, TOWN.x, TOWN.y);
  const bare = starterGear(KATANA);
  await expect.poll(() => entity(page, NEIGHBOR)).toMatchObject({
    figure: figureKey(look, { ...bare, armor: ARMOR }),
  });
  await expect.poll(() => entity(other, ME)).toMatchObject({ figure: figureKey(0, bare) });

  // 가방에서 꺼내 입는다.
  const armor = server.give(ME, ARMOR);
  // 끼기 전에 가방에서 고르면 꼈을 때의 모습이 보이고, 끼고 나면 볼 것이 없다.
  await page.getByRole('button', { name: /^가방/ }).click();
  await page.locator(`[data-uid="${armor}"]`).click();
  const tried = page.getByRole('img', { name: '끼면 보일 모습' });
  await expect(tried).toBeVisible();
  server.actAs(ME, { type: 'Equip', uid: armor, slot: Slot.Armor });
  const armored = { ...bare, armor: ARMOR };
  await expect.poll(async () => (await self(page)).figure).toBe(figureKey(0, armored));
  await expect(tried).toHaveCount(0);
  await expect.poll(async () => (await entity(other, ME))?.figure).toBe(figureKey(0, armored));
  expect(figureKey(0, armored)).not.toBe(figureKey(0, bare));

  const accessory = server.give(ME, ACCESSORY);
  server.actAs(ME, { type: 'Equip', uid: accessory, slot: Slot.Accessory });
  const full = { ...armored, accessory: ACCESSORY };
  await expect.poll(async () => (await self(page)).figure).toBe(figureKey(0, full));
  await expect.poll(async () => (await entity(other, ME))?.figure).toBe(figureKey(0, full));
  // 다음에 처음 화면에서 보일 그림도 낀 것을 따른다.
  await expect.poll(() => saved(page)).toMatchObject({ worn: full });
  // 겉모습 창의 미리 보기도 지금 낀 것을 입고 있고, 고른 겉모습은 그대로다.
  await page.keyboard.press('KeyL');
  expect(await pressed(lookWindow(page))).toBe(0);

  server.actAs(ME, { type: 'Unequip', uid: armor });
  const light = { ...bare, accessory: ACCESSORY };
  await expect.poll(async () => (await self(page)).figure).toBe(figureKey(0, light));
  await expect.poll(async () => (await entity(other, ME))?.figure).toBe(figureKey(0, light));
  expect(await self(page)).toMatchObject({ look: 0 });
});

test('쓰러져 있는 동안에는 겉모습을 바꾸지 못한다고 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await choose(page, FIRST);
  await start(page, ME);
  await page.keyboard.press('KeyL');
  const window = lookWindow(page);
  await option(window, '성별', 1).click();
  const apply = window.locator('[data-key="apply"]');
  await expect(apply).toBeEnabled();
  server.broadcast({ type: 'Death', id: server.idOf(ME) });
  await expect(apply).toBeDisabled();
  await expect(apply).toHaveText('쓰러져 있어 바꿀 수 없습니다');
});

test('겉모습 창은 L로 여닫고, 열어 둔 채로 걷고 단추를 자판으로 누른다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await choose(page, FIRST);
  await start(page, ME);
  await page.keyboard.press('KeyL');
  const window = lookWindow(page);
  await expect(window).toBeVisible();

  await option(window, '옷 색', LAST.outfitColor).focus();
  await page.keyboard.press('Enter');
  await expect(option(window, '옷 색', LAST.outfitColor)).toHaveAttribute('aria-pressed', 'true');
  // 단추에 초점이 있어도 걷는다.
  const { x } = await self(page);
  await page.keyboard.down('ArrowRight');
  await expect.poll(async () => (await self(page)).x).toBeGreaterThan(x);
  await page.keyboard.up('ArrowRight');

  await window.locator('[data-key="apply"]').focus();
  await page.keyboard.press('Enter');
  const look = packLook({ ...FIRST, outfitColor: LAST.outfitColor });
  await expect.poll(async () => (await self(page)).look).toBe(look);

  await page.keyboard.press('KeyL');
  await expect(window).toBeHidden();
  // 다시 열면 지금 모습에서 시작한다.
  await page.keyboard.press('KeyL');
  expect(await pressed(window)).toBe(look);
});

for (const viewport of [
  { width: 360, height: 740 },
  { width: 700, height: 800 },
  { width: 960, height: 600 },
  { width: 1024, height: 640 },
  { width: 1280, height: 720 },
]) {
  test(`${viewport.width}×${viewport.height}에서 모습을 고르는 단추가 넘치거나 겹치지 않는다`, async ({ browser, server }) => {
    const page = await open(browser, server, { viewport });
    await expectTidy(page, page.locator('.looks'), viewport.width);
    // 모습과 무기가 서로를 가리지 않는다.
    const [looks, weapons] = [await box(page.locator('.looks')), await box(page.locator('.weapons'))];
    const apart = looks.x + looks.width <= weapons.x || looks.y + looks.height <= weapons.y;
    expect(apart, '모습과 무기가 겹친다').toBe(true);

    await start(page, ME);
    await page.getByRole('button', { name: '겉모습', exact: true }).click();
    const window = lookWindow(page);
    await expectTidy(page, window, viewport.width);
    const [frame, apply] = [await box(window), await box(window.locator('[data-key="apply"]'))];
    expect(frame.y).toBeGreaterThanOrEqual(0);
    expect(frame.y + frame.height).toBeLessThanOrEqual(viewport.height);
    // 스크롤하지 않아도 바꾸기 단추가 보인다.
    expect(apply.y + apply.height).toBeLessThanOrEqual(frame.y + frame.height);
  });
}

const box = async (locator: Locator) => (await locator.boundingBox())!;

/** `root` 안의 고르는 단추가 모두 `root` 안에 있고 서로 겹치지 않으며, 화면이 옆으로 넘치지 않는다. */
async function expectTidy(page: Page, root: Locator, width: number): Promise<void> {
  await expect(shown(root)).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
  const frame = await box(root);
  const boxes = await root
    .locator('.look-views, .look-row button, .look-random')
    .evaluateAll((all) => all.map((element) => element.getBoundingClientRect().toJSON() as DOMRect));
  expect(boxes.length).toBeGreaterThan(LOOK_FIELDS.length);
  for (const [i, a] of boxes.entries()) {
    expect(a.width * a.height, '보이지 않는 단추').toBeGreaterThan(0);
    expect(a.left).toBeGreaterThanOrEqual(frame.x);
    expect(a.right).toBeLessThanOrEqual(frame.x + frame.width + 0.5);
    for (const b of boxes.slice(i + 1)) {
      const overlap = a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
      expect(overlap, '단추가 겹친다').toBe(false);
    }
  }
}
