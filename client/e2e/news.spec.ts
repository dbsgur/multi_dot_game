import { type Page, expect } from '@playwright/test';
import { BOSS } from '../src/game/data';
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
