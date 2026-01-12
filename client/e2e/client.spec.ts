import {
  type Browser,
  type BrowserContext,
  type BrowserContextOptions,
  type Page,
  expect,
  test as base,
} from '@playwright/test';
import { KickReason, RejectCode } from '../src/net/protocol';
import { MockServer } from './support/mock-server';
import { entity, say, self, waitOnline } from './support/player';

/** 서버 없이 화면만 시험한다. */
const test = base.extend<{ server: MockServer }>({
  server: async ({}, use) => {
    const server = new MockServer();
    await use(server);
    server.stop();
  },
});

async function open(
  browser: Browser,
  server: MockServer,
  options: BrowserContextOptions = {},
): Promise<Page> {
  const viewport = { width: 960, height: 640 };
  return openTab(await browser.newContext({ viewport, ...options }), server);
}

async function openTab(context: BrowserContext, server: MockServer): Promise<Page> {
  const page = await context.newPage();
  await server.attach(page);
  await page.goto('/?debug');
  return page;
}

async function start(page: Page, nickname: string): Promise<void> {
  await page.getByLabel('닉네임').fill(nickname);
  await page.getByRole('button', { name: '시작' }).click();
  await waitOnline(page);
}

test('닉네임과 직업을 고르면 바로 시작하고, 오류는 그 자리에 보인다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await expect(page.getByLabel('닉네임')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('닉네임을 입력해 주세요.');
  await page.getByLabel('닉네임').fill('운영자');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('쓸 수 없는 닉네임입니다.');

  await page.getByRole('radio', { name: /술사/ }).check();
  await start(page, '나그네');
  await expect(page.getByLabel('내 정보')).toContainText('나그네술사');
  await expect(page.getByLabel('지도').first()).toContainText('마을');
});

test('누르고 있으면 계속 걷고, 창을 벗어나면 멈춘다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  const from = await self(page);
  await page.keyboard.down('KeyD');
  await expect.poll(async () => (await self(page)).x - from.x).toBeGreaterThanOrEqual(3);
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await page.waitForTimeout(400);
  const stopped = (await self(page)).x;
  await page.waitForTimeout(800);
  expect((await self(page)).x).toBe(stopped);
});

test('대화 중에는 걷지 않고, 한글 조합을 끝내는 Enter로는 보내지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  const from = await self(page);
  const input = page.getByLabel('대화 입력');

  await page.keyboard.press('Enter');
  await expect(input).toBeFocused();
  await page.keyboard.type('wasd');
  await input.fill('안녕');
  for (const init of [{ isComposing: true }, { keyCode: 229 }]) {
    await input.dispatchEvent('keydown', { key: 'Enter', code: 'Enter', ...init });
  }
  await expect(input).toHaveValue('안녕');
  await expect(input).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('log')).toHaveText('나그네 안녕');
  await expect(input).not.toBeFocused();
  expect(server.received.filter(({ type }) => type === 'Chat')).toEqual([
    { type: 'Chat', text: '안녕' },
  ]);

  await page.keyboard.press('Enter');
  await page.keyboard.press('Escape');
  await expect(input).not.toBeFocused();
  expect(await self(page)).toEqual(from);
});

test('보내지 못한 말은 입력칸에 남는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  const input = page.getByLabel('대화 입력');
  const log = page.getByRole('log');

  await say(page, '너무 빠른 말');
  await expect(input).toHaveValue('');
  server.broadcast({ type: 'Reject', code: RejectCode.ChatLimit });
  await expect(input).toHaveValue('너무 빠른 말');

  await page.keyboard.press('Enter');
  await input.fill('쓰던 말');
  server.broadcast({ type: 'Reject', code: RejectCode.ChatLimit });
  await expect(log).toContainText(/(말이 너무 빠릅니다.*){2}/);
  await expect(input).toHaveValue('쓰던 말');

  server.down = true;
  server.dropAll();
  await expect(page.locator('.overlay')).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(log).toContainText('연결이 끊겨 보내지 못했습니다.');
  await expect(input).toHaveValue('쓰던 말');
  server.down = false;
  await waitOnline(page);
  await page.keyboard.press('Enter');
  await expect(log).toContainText('나그네 쓰던 말');
  await expect(input).toHaveValue('');
});

test('두 사람이 서로의 움직임과 말을 본다', async ({ browser, server }) => {
  const [first, second] = [await open(browser, server), await open(browser, server)];
  await start(first, '가람');
  await start(second, '나래');
  await expect.poll(() => entity(second, '가람')).not.toBeNull();
  await first.keyboard.down('ArrowLeft');
  await first.waitForTimeout(1000);
  await first.keyboard.up('ArrowLeft');
  await first.waitForTimeout(1000);
  const { x, y } = await self(first);
  await expect.poll(() => entity(second, '가람')).toMatchObject({ x, y, shownX: x, shownY: y });
  await say(first, '반가워요');
  await expect(second.getByRole('log')).toHaveText('가람 반가워요');
});

test('화면이 멈췄다 돌아오면 밀린 움직임을 다시 보여 주지 않는다', async ({ browser, server }) => {
  const [first, second] = [await open(browser, server), await open(browser, server)];
  // 탭이 뒤로 가면 rAF만 멈추고 메시지는 계속 온다.
  await second.addInitScript(() => {
    const original = window.requestAnimationFrame.bind(window);
    let paused = false;
    let waiting: FrameRequestCallback[] = [];
    window.requestAnimationFrame = (callback) =>
      original((now) => (paused ? waiting.push(callback) : callback(now)));
    Object.assign(window, {
      setPaused(value: boolean) {
        paused = value;
        if (!paused) waiting.splice(0).forEach((callback) => original(callback));
      },
    });
  });
  await second.reload();
  await start(first, '가람');
  await start(second, '나래');
  await second.evaluate('setPaused(true)');
  await first.keyboard.down('ArrowLeft');
  await first.waitForTimeout(3000);
  await first.keyboard.up('ArrowLeft');
  await first.waitForTimeout(1000);
  const { x, y } = await self(first);
  await second.evaluate('setPaused(false)');
  expect(await entity(second, '가람')).toMatchObject({ x, y, shownX: x, shownY: y });
});

test('끊기면 알리고 저절로 다시 접속한다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.down = true;
  server.dropAll();
  await expect(page.getByRole('status')).toContainText('연결이 끊겨 다시 접속하고 있습니다');
  server.down = false;
  await waitOnline(page);
  await expect(page.locator('.overlay')).toBeHidden();
});

test('서버가 끊으면서 알려 준 이유를 보여 준다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.kickAll(KickReason.ServerFull, '서버가 가득 찼습니다.');
  await expect(page.getByRole('status')).toHaveText(
    '서버가 가득 찼습니다. 저절로 다시 접속하고 있습니다. (1번째 시도)',
  );
  await waitOnline(page);
});

test('다른 곳에서 접속하면 멈추고, 토큰이 틀리면 처음 화면으로 간다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.kickAll(KickReason.Replaced, '다른 곳에서 접속했습니다');
  await expect(page.getByRole('status')).toContainText('다른 곳에서 접속했습니다');
  await page.waitForTimeout(2500);
  expect(server.received.filter(({ type }) => type === 'Hello')).toHaveLength(1);
  await page.getByRole('button', { name: '여기서 다시 접속' }).click();
  await waitOnline(page);

  await page.evaluate(() =>
    localStorage.setItem('character', JSON.stringify({ token: 'x', name: '유령', job: 0 })),
  );
  await page.reload();
  await page.getByRole('button', { name: '이어하기' }).click();
  await expect(page.getByRole('alert')).toHaveText('유령 캐릭터를 찾을 수 없습니다.');
  await expect(page.getByLabel('닉네임')).toBeFocused();
  expect(await page.evaluate(() => localStorage.getItem('character'))).toBeNull();
});

test('옛 캐릭터로 남아 있던 탭이 다른 탭에서 만든 캐릭터를 지우지 않는다', async ({ browser, server }) => {
  const old = await open(browser, server);
  await old.evaluate(() =>
    localStorage.setItem('character', JSON.stringify({ token: 'x', name: '유령', job: 0 })),
  );
  await old.reload();
  await expect(old.getByRole('button', { name: '이어하기' })).toBeVisible();

  const tab = await openTab(old.context(), server);
  await tab.getByRole('button', { name: '새로 시작' }).click();
  await start(tab, '나그네');

  await old.getByRole('button', { name: '이어하기' }).click();
  await expect(old.getByRole('alert')).toHaveText('유령 캐릭터를 찾을 수 없습니다.');
  await expect(old.locator('.resume')).toContainText('나그네');
});

test('터치 화면에서는 키보드가 있어야 걸을 수 있다고 알린다', async ({ browser, server }) => {
  const viewport = { width: 360, height: 640 };
  const page = await open(browser, server, { viewport, isMobile: true, hasTouch: true });
  await start(page, '여덟글자긴닉네임');
  await expect(page.getByText('키보드가 있어야 걸을 수 있습니다.')).toBeInViewport({ ratio: 1 });
  await expect(page.getByText('이동 방향키 · WASD')).toBeHidden();
});

test('너비 360px에서도 겹치거나 넘치지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server, { viewport: { width: 360, height: 640 } });
  await expect(page.getByRole('button', { name: '시작' })).toBeInViewport({ ratio: 1 });
  await start(page, '여덟글자긴닉네임');
  await say(page, '가'.repeat(100));
  const boxes = await Promise.all(
    ['.me', '.minimap', '.chat'].map((selector) => page.locator(selector).boundingBox()),
  );
  for (const box of boxes) {
    expect(box!.x).toBeGreaterThanOrEqual(0);
    expect(box!.x + box!.width).toBeLessThanOrEqual(360);
    expect(box!.y + box!.height).toBeLessThanOrEqual(640);
  }
  expect(boxes[0]!.x + boxes[0]!.width).toBeLessThanOrEqual(boxes[1]!.x);
});
