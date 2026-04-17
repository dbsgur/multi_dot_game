import { type Page, expect } from '@playwright/test';
import { CooldownKey, RejectCode, Slot } from '../src/net/protocol';
import { open, start, test } from './support/mock-page';
import { self } from './support/player';

const NAME = '나그네';
/** `(종류 − 1) × 6 + (단계 − 1) × 2 + 등급 + 1` */
const [WOOD_GLAIVE, IRON_KATANA, BRONZE_KATANA, WOOD_ORB, COTTON_ROBE, FIREFLY_RING] = [1, 8, 9, 43, 55, 62];
const GOBLIN = 4;
/** 동쪽 문 밖의 길. */
const FIELD = { x: 160, y: 128 };

const bag = (page: Page) => page.getByRole('dialog', { name: '가방' });
const slot = (page: Page, name: RegExp) => bag(page).getByRole('button', { name });

test('가방에서 지금 낀 것과 비교하고 끼운다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME, '카타나');
  server.give(NAME, IRON_KATANA, 2);
  server.give(NAME, COTTON_ROBE);
  await page.keyboard.press('i');
  await expect(bag(page)).toContainText('2 / 30칸');

  await slot(page, /^무쇠 카타나 \+2/).click();
  const detail = page.getByRole('group', { name: '고른 장비' });
  await expect(detail).toContainText('나무 카타나와 비교한 숫자입니다.');
  await expect(detail).toContainText('공격력9▲5');
  await detail.getByRole('button', { name: '손에 들기' }).click();
  await expect(detail).toContainText('들고 있음');
  await expect(detail).toContainText('손에 든 무기는 벗을 수 없습니다');

  await slot(page, /^나무 카타나/).click();
  await detail.getByRole('button', { name: '예비로 끼우기' }).click();
  await expect(detail.getByRole('button', { name: '손의 무기와 바꾸기' })).toBeVisible();

  await slot(page, /^무명옷/).click();
  await expect(detail).toContainText('방어력3▲3');
  await detail.getByRole('button', { name: '끼우기' }).click();
  await expect(bag(page)).toContainText('0 / 30칸');
  await detail.getByRole('button', { name: '벗기' }).click();
  await expect(bag(page)).toContainText('1 / 30칸');
});

test('벗기를 두 번 눌러도 도로 입거나 다른 말이 뜨지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  const uid = server.give(NAME, COTTON_ROBE, 0, Slot.Armor);
  await page.keyboard.press('i');
  await slot(page, /^무명옷/).click();
  const [off, on] = [
    bag(page).getByRole('button', { name: '벗기' }),
    bag(page).getByRole('button', { name: '끼우기' }),
  ];
  for (let i = 0; i < 10; i++) {
    const { x, y } = (await off.boundingBox())!;
    await page.mouse.click(x + 20, y + 10);
    await page.waitForTimeout(i * 30);
    await page.mouse.click(x + 20, y + 10);
    await expect(on).toBeEnabled();
    await expect(bag(page).getByRole('status')).toHaveCount(0);
    await on.click();
    await expect(off).toBeEnabled();
  }
  const asked = server.received.filter(({ type }) => type === 'Equip' || type === 'Unequip');
  expect(asked).toEqual(
    Array.from({ length: 10 }, () => [
      { type: 'Unequip', uid },
      { type: 'Equip', uid, slot: Slot.Armor },
    ]).flat(),
  );
  await expect(page.getByText('지금은 공격할 수 없는 대상입니다.')).toHaveCount(0);
});

test('그사이 바뀐 장비라 거절되면 창 안에 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  server.give(NAME, COTTON_ROBE);
  await page.keyboard.press('i');
  await slot(page, /^무명옷/).click();
  server.take(NAME, COTTON_ROBE);
  await bag(page).getByRole('button', { name: '끼우기' }).click();
  await expect(bag(page).getByRole('status')).toHaveText('이미 바뀐 장비입니다.');
  await expect(page.getByText('지금은 공격할 수 없는 대상입니다.')).toHaveCount(0);

  // 싸우다 온 것은 전투 문구 그대로다.
  server.send(NAME, { type: 'Reject', code: RejectCode.NotFound });
  await expect(page.getByText('지금은 공격할 수 없는 대상입니다.')).toBeVisible();
});

test('레벨이 모자라면 이유를 보이고 끼울 수 없다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  server.give(NAME, BRONZE_KATANA);
  await page.keyboard.press('b');
  await slot(page, /^청동 카타나.*11레벨부터/).click();
  await expect(bag(page)).toContainText('11레벨부터 낄 수 있습니다. 지금 1레벨입니다.');
  await expect(bag(page).getByRole('button', { name: '손에 들기' })).toBeDisabled();
});

test('창이 열려 있어도 걷고, Esc로 닫는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('i');
  await expect(bag(page)).toBeVisible();
  const from = await self(page);
  await page.keyboard.down('ArrowRight');
  await expect.poll(async () => (await self(page)).x - from.x).toBeGreaterThanOrEqual(2);
  await page.keyboard.up('ArrowRight');
  // 마우스로 누른 뒤에도 Space와 걷기 키는 게임 것이다.
  await slot(page, /^나무 카타나/).click();
  const there = (await self(page)).x;
  await page.keyboard.down('ArrowLeft');
  await expect.poll(async () => there - (await self(page)).x).toBeGreaterThanOrEqual(2);
  await page.keyboard.up('ArrowLeft');
  await page.keyboard.press('Escape');
  await expect(bag(page)).toBeHidden();
  await page.keyboard.press('i');
  await page.keyboard.press('i');
  await expect(bag(page)).toBeHidden();
});

test('자판만으로 고르고 끼운다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  for (const item of [WOOD_GLAIVE, WOOD_ORB, COTTON_ROBE]) server.give(NAME, item);
  await page.keyboard.press('i');
  await expect(bag(page)).toContainText('3 / 30칸');
  const from = await self(page);
  // 닫기 → 낀 장비 → 가방 속 장비.
  for (let i = 0; i < 3; i++) await page.keyboard.press('Tab');
  await expect(slot(page, /^나무 언월도/)).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(slot(page, /^무명옷/)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(slot(page, /^무명옷/)).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(bag(page).getByRole('button', { name: '끼우기' })).toBeFocused();
  await page.keyboard.press('Space');
  await expect(bag(page)).toContainText('2 / 30칸');
  await page.keyboard.press('Escape');
  await expect(bag(page)).toBeHidden();
  expect(await self(page)).toMatchObject({ x: from.x, y: from.y });
});

test('얻은 장비, 거의 찬 가방, 저절로 팔린 것을 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  const toasts = page.getByRole('list', { name: '알림' });
  server.give(NAME, FIREFLY_RING);
  await expect(toasts).toContainText('반딧불 반지 얻음');
  await expect(page.getByRole('button', { name: '가방, 새 장비 있음' })).toBeVisible();
  await page.keyboard.press('i');
  await expect(slot(page, /^반딧불 반지, 새로 얻음/)).toBeVisible();
  await page.keyboard.press('i');
  await expect(page.getByRole('button', { name: '가방', exact: true })).toBeVisible();

  for (let i = 0; i < 26; i++) server.give(NAME, COTTON_ROBE);
  await expect(toasts).toContainText('가방이 거의 찼습니다. (27/30)');
  server.send(NAME, { type: 'AutoSold', item: COTTON_ROBE, plus: 0, gold: 10 });
  await expect(toasts).toContainText('가방이 가득 차 무명옷을 10골드에 팔았습니다.');
});

test('싸우는 중이라 거절되면 창 안에 이유가 보인다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('i');
  server.send(NAME, { type: 'Reject', code: 8 });
  await expect(bag(page).getByRole('status')).toHaveText('싸운 지 5초가 지나야 장비를 바꿀 수 있습니다.');
});

test('싸우다 가방에서 무기를 잇달아 바꾸면 아직 바꿀 수 없다고 창 안에 알린다', async ({ browser, server }) => {
  Object.assign(server.spawn, FIELD);
  Object.assign(server.newcomer, { level: 30, boons: { slots: 1 } });
  const page = await open(browser, server);
  const foe = server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  server.foes.get(foe)!.hp = 1e6;
  server.afflict(foe, 'stun', 1, 60_000);
  await start(page, NAME);
  server.give(NAME, WOOD_ORB, 0, Slot.Spare);
  server.give(NAME, WOOD_GLAIVE, 0, Slot.Extra);
  await page.keyboard.press('Space');
  await expect.poll(() => server.received.some(({ type }) => type === 'Attack')).toBe(true);
  await page.keyboard.press('i');
  const [status, hold] = [bag(page).getByRole('status'), bag(page).getByRole('button', { name: /^손/ })];
  await slot(page, /^유리 오브/).click();
  await hold.click();
  await expect.poll(async () => (await self(page)).weapon).toBe(WOOD_ORB);
  await slot(page, /^나무 언월도/).click();
  await expect(hold).not.toHaveAttribute('aria-disabled');
  await hold.click();
  await expect(status).toHaveText('아직 쓸 수 없습니다.');
  expect((await self(page)).weapon).toBe(WOOD_ORB);

  await expect.poll(() => page.evaluate((key) => window.__game!.cooldowns[key] ?? 0, CooldownKey.Swap)).toBe(0);
  await hold.click();
  await expect.poll(async () => (await self(page)).weapon).toBe(WOOD_GLAIVE);
  await expect(status).toHaveCount(0);

  // 바꾸기 직전에 한 공격의 거절이 먼저 와도, 바뀌고 나면 남지 않는다.
  await expect.poll(() => page.evaluate((key) => window.__game!.cooldowns[key] ?? 0, CooldownKey.Swap)).toBe(0);
  await slot(page, /^유리 오브/).click();
  await expect(hold).not.toHaveAttribute('aria-disabled');
  server.early.push({ type: 'Reject', code: RejectCode.Cooldown });
  await hold.click();
  await expect.poll(async () => (await self(page)).weapon).toBe(WOOD_ORB);
  await expect(status).toHaveCount(0);

  // 가방을 열어 둔 채 때리다 온 것은 저절로 풀리므로 알리지 않는다.
  await expect(bag(page).getByRole('button', { name: '다음 무기로 바꾸기' })).not.toHaveAttribute('aria-disabled');
  server.send(NAME, { type: 'Reject', code: RejectCode.Cooldown });
  await page.waitForTimeout(300);
  await expect(status).toHaveCount(0);
  await expect(page.getByText('아직 쓸 수 없습니다.')).toHaveCount(0);
});

test('끼고 있던 장신구를 잃지 않고 갈아 낀다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  server.give(NAME, FIREFLY_RING, 0, Slot.Accessory);
  server.give(NAME, 61);
  await page.keyboard.press('i');
  await slot(page, /^도토리 목걸이/).click();
  // 바꾸면 없어지는 마력도 보인다.
  await expect(bag(page)).toContainText('마력0▼20');
  await bag(page).getByRole('button', { name: '끼우기' }).click();
  await expect(slot(page, /^반딧불 반지, 희귀/)).toBeVisible();
});
