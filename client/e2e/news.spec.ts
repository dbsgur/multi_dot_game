import { type Page, expect } from '@playwright/test';
import { BOSS, ITEMS } from '../src/game/data';
import { open, start, test } from './support/mock-page';

/** 동쪽 문 밖의 길. */
const FIELD = { x: 160, y: 128 };

/** 화면 위에 큰 글씨로 떠 있는 제목. */
const title = (page: Page) => page.locator('.banner strong');

test.beforeEach(({ server }) => {
  Object.assign(server.spawn, FIELD);
});

test('겹친 배너는 덮이지 않고 차례로 뜬다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  await expect(title(page)).toHaveText('초급 사냥터');
  server.setMember('나그네', { level: 2 });
  server.summonBoss();
  await expect(title(page)).toHaveText('초급 사냥터');
  await expect(title(page)).toHaveText('레벨 2');
  await expect(title(page)).toHaveText(`${BOSS.name} 등장`);
  await expect(title(page)).toBeHidden();
});

test('보상을 받으며 보스를 잡으면 받은 것을 배너로 한 번 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  const boss = server.summonBoss();
  await expect(title(page)).toHaveText(`${BOSS.name} 등장`);
  const { id: item, name } = [...ITEMS.values()].find(({ key }) => key === 'katana_3a')!;
  server.endBoss(
    boss, '나그네', { type: 'Death', id: boss },
    { type: 'Reward', exp: 3920, gold: 2800, help: false }, { type: 'Loot', uid: 9, item },
  );
  await expect(title(page)).toHaveText(`${BOSS.name}를 쓰러뜨렸습니다`);
  await expect(page.locator('.banner p')).toHaveText(`+3920 경험치 +2800 골드 ${name}`);
  await expect(title(page)).toBeHidden();
  await page.waitForTimeout(1000);
  await expect(title(page)).toBeHidden();
});

test('보스가 떠나거나 보상을 받지 못하면 배너가 뜨지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  const boss = server.summonBoss();
  await expect(title(page)).toHaveText(`${BOSS.name} 등장`);
  await expect(title(page)).toBeHidden();
  server.endBoss(boss, '나그네');
  await expect(page.getByLabel('지도').first()).toContainText('뒤 등장');
  await page.waitForTimeout(500);
  await expect(title(page)).toBeHidden();
});
