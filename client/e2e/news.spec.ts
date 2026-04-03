import { type Page, expect } from '@playwright/test';
import { BOSS, ITEMS } from '../src/game/data';
import { Channel } from '../src/net/protocol';
import type { FakeServer } from './support/fake-server';
import { open, start, test } from './support/mock-page';

/** 동쪽 문 밖의 길. */
const FIELD = { x: 160, y: 128 };
const TOWN = { x: 128, y: 128 };
const NOTICE = { type: 'Chat', channel: Channel.Notice, id: 0 } as const;

/** 화면 위에 큰 글씨로 떠 있는 제목. */
const title = (page: Page) => page.locator('.banner strong');

/** 함께 싸워 점수를 채운 사람에게만 보스를 잡았다고 알린다. */
async function fought(server: FakeServer, page: Page): Promise<void> {
  server.send('나그네', { type: 'BossPoints', points: 6, need: 6 });
  await expect.poll(() => page.evaluate(() => window.__game?.boss?.points)).toBe(6);
}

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

test('새 스킬이 열린 레벨업 배너는 여느 레벨업보다 오래 뜬다', async ({ browser, server }) => {
  server.newcomer.level = 8;
  const page = await open(browser, server);
  await start(page, '나그네');
  await expect(title(page)).toHaveText('초급 사냥터');
  const showing = () => page.locator('.banner > div').evaluate((el) => getComputedStyle(el).animationDuration);
  server.setMember('나그네', { level: 9 });
  await expect(title(page)).toHaveText('레벨 9');
  expect(await showing()).toBe('3.2s');
  server.setMember('나그네', { level: 10 });
  await expect(title(page)).toHaveText('레벨 10');
  const shownAt = Date.now();
  expect(await showing()).toBe('6s');
  await expect(page.locator('.banner p').first()).toContainText('새 스킬');
  await expect(title(page)).toBeHidden({ timeout: 8000 });
  expect(Date.now() - shownAt).toBeGreaterThan(5000);
});

test('보상을 받으며 보스를 잡으면 받은 것을 배너로 한 번 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  const boss = server.summonBoss();
  await expect(title(page)).toHaveText(`${BOSS.name} 등장`);
  await fought(server, page);
  const { id: item, name } = [...ITEMS.values()].find(({ key }) => key === 'katana_3a')!;
  server.endBoss(
    boss, '나그네', { type: 'Death', id: boss },
    { type: 'Reward', exp: 3920, gold: 100, help: false }, { type: 'Loot', uid: 9, item },
  );
  await expect(title(page)).toHaveText(`${BOSS.name}를 쓰러뜨렸습니다`);
  await expect(page.locator('.banner p')).toHaveText(`+3,920 경험치 +100 골드 ${name}`);
  await expect(title(page)).toBeHidden();
  await page.waitForTimeout(1000);
  await expect(title(page)).toBeHidden();
});

test('희귀 장비를 얻으면 배너로 알리고, 보스를 잡은 배너와 겹치면 그 뒤에 띄운다', async ({ browser, server }) => {
  const rare = [...ITEMS.values()].find(({ name }) => name === '이무기 비늘')!;
  const page = await open(browser, server);
  await start(page, '나그네');
  await expect(title(page)).toHaveText('초급 사냥터');
  server.give('나그네', rare.id);
  await expect(title(page)).toHaveText('희귀! 이무기 비늘');
  await expect(title(page)).toBeHidden();

  // 이미 가진 것은 다시 접속해도 새로 얻은 것이 아니다.
  await page.reload();
  await page.getByRole('button', { name: /이어/ }).click();
  await expect.poll(() => page.evaluate(() => window.__game?.bag.length)).toBe(2);
  await expect(title(page)).toHaveText('초급 사냥터');
  await expect(title(page)).toBeHidden();

  const boss = server.summonBoss();
  await expect(title(page)).toHaveText(`${BOSS.name} 등장`);
  await fought(server, page);
  server.endBoss(
    boss, '나그네', { type: 'Death', id: boss },
    { type: 'Reward', exp: 3920, gold: 100, help: false }, { type: 'Loot', uid: 9, item: rare.id },
  );
  await expect(title(page)).toHaveText(`${BOSS.name}를 쓰러뜨렸습니다`);
  await expect(title(page)).toHaveText('희귀! 이무기 비늘');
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

test('운영자 공지는 배너와 대화창에, 보스 소식은 대화창에만 뜬다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await page.clock.setFixedTime(new Date(2026, 0, 1, 0, 5));
  await start(page, '나그네');
  await expect(title(page)).toHaveText('초급 사냥터');
  const log = page.getByRole('log');
  server.broadcast({ ...NOTICE, name: '', text: '잿빛 이무기가 1분 뒤 떠납니다' });
  await expect(log).toHaveText('잿빛 이무기가 1분 뒤 떠납니다');
  server.broadcast({ ...NOTICE, name: '공지', text: '5분 뒤 서버를 껐다 켭니다' });
  await expect(log).toContainText('[공지 00:05] 5분 뒤 서버를 껐다 켭니다');
  // 먼저 떠 있던 배너를 덮지 않는다.
  await expect(title(page)).toHaveText('초급 사냥터');
  await expect(title(page)).toHaveText('공지');
  const shownAt = Date.now();
  await expect(page.locator('.banner p')).toHaveText('5분 뒤 서버를 껐다 켭니다');
  await expect(title(page)).toBeHidden({ timeout: 8000 });
  expect(Date.now() - shownAt).toBeGreaterThan(5000);
});

for (const [width, height] of [[1024, 640], [1280, 720], [360, 740]] as const) {
  test(`${width}x${height}: 100자 공지도 잘리지 않고 다른 칸을 가리지 않는다`, async ({ browser, server }) => {
    Object.assign(server.spawn, TOWN);
    const page = await open(browser, server, { viewport: { width, height } });
    await start(page, '나그네');
    for (const text of ['가나다라마바사아자차'.repeat(10), '늘 고맙습니다. '.repeat(12).trim()]) {
      server.broadcast({ ...NOTICE, name: '공지', text });
      await expect(page.locator('.banner p')).toHaveText(text, { timeout: 10_000 });
      const overlaps = await page.evaluate(() => {
        const box = document.querySelector('.banner-notice')!;
        const { left, right, top, bottom } = box.getBoundingClientRect();
        const covered = ['.me', '.corner', '.skill-bar'].filter((name) => {
          const other = document.querySelector(name)!.getBoundingClientRect();
          return left < other.right && other.left < right && top < other.bottom && other.top < bottom;
        });
        const cut = left < 0 || right > innerWidth || box.scrollWidth > box.clientWidth;
        return [...covered, ...(cut ? ['잘림'] : [])];
      });
      expect(overlaps).toEqual([]);
    }
  });
}

test('쓰러져 있을 때 뜬 배너는 쓰러졌다는 칸과 겹치지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.broadcast({ ...NOTICE, name: '공지', text: '늘 고맙습니다. '.repeat(12).trim() });
  await expect(title(page)).toHaveText('공지');
  server.send('나그네', { type: 'Death', id: server.idOf('나그네') });
  const panel = page.getByLabel('쓰러짐').locator('.panel');
  await expect(panel).toBeVisible();
  const [death, notice] = [await panel.boundingBox(), await page.locator('.banner-notice').boundingBox()];
  expect(notice!.y).toBeGreaterThanOrEqual(death!.y + death!.height);
});
