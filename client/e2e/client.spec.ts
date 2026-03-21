import { expect } from '@playwright/test';
import { Channel, KickReason, RejectCode } from '../src/net/protocol';
import { open, start, test } from './support/mock-page';
import { entity, say, self, waitOnline } from './support/player';
import { map } from './support/walker';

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

  await page.keyboard.press('Enter');
  await expect(input).toHaveValue('');
  server.broadcast({ type: 'Chat', channel: Channel.System, id: 0, name: '', text: '3분 뒤에 말할 수 있습니다' });
  server.broadcast({ type: 'Reject', code: RejectCode.Muted });
  await expect(input).toHaveValue('쓰던 말');
  await expect(log.locator('li').last()).toHaveText('3분 뒤에 말할 수 있습니다');

  await input.fill('끊긴 뒤의 말');
  server.down = true;
  server.dropAll();
  await expect(page.locator('.overlay')).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(log).toContainText('연결이 끊겨 보내지 못했습니다.');
  await expect(input).toHaveValue('끊긴 뒤의 말');
  server.down = false;
  await waitOnline(page);
  await page.keyboard.press('Enter');
  await expect(log).toContainText('나그네 끊긴 뒤의 말');
  await expect(input).toHaveValue('');
});

test('위로 올려 읽는 동안 온 말은 단추로 알리고, 내가 말하면 맨 아래로 간다', async ({ browser, server }) => {
  const page = await open(browser, server, { viewport: { width: 1024, height: 640 } });
  await start(page, '나그네');
  server.addPlayer('달빛', 1, 130, 128);
  const log = page.getByRole('log');
  const unread = page.getByRole('button', { name: '새 말' });
  const hears = (text: string) => server.actAs('달빛', { type: 'Chat', text });
  for (let i = 1; i <= 20; i++) hears(`말 ${i}`);
  await expect(log.locator('li').last()).toBeInViewport({ ratio: 1 });
  await expect(unread).toBeHidden();

  const scrollUp = async () => {
    await log.hover();
    await page.mouse.wheel(0, -60);
    await expect.poll(() => gapBelow()).toBeGreaterThan(40);
  };
  const gapBelow = () => log.evaluate((el) => el.scrollHeight - el.scrollTop - el.clientHeight);
  await scrollUp();
  await expect(unread).toBeHidden();
  const top = await log.evaluate((el) => el.scrollTop);
  hears('못 본 말');
  await expect(unread).toBeInViewport({ ratio: 1 });
  expect(await log.evaluate((el) => el.scrollTop)).toBe(top);
  const [button, input] = [await unread.boundingBox(), await page.getByLabel('대화 입력').boundingBox()];
  expect(button!.y + button!.height).toBeLessThanOrEqual(input!.y);

  await unread.click();
  await expect(unread).toBeHidden();
  await expect(page.getByText('못 본 말')).toBeInViewport({ ratio: 1 });
  // 누른 뒤의 Space는 공격이다.
  await page.keyboard.press('Space');
  await expect(page.getByText('마을에서는 공격할 수 없습니다.')).toBeVisible();

  await scrollUp();
  hears('또 못 본 말');
  await expect(unread).toBeVisible();
  await page.mouse.wheel(0, 500);
  await expect(unread).toBeHidden();

  await scrollUp();
  hears('마지막 말');
  await expect(unread).toBeVisible();
  await say(page, '여기 있어요');
  await expect(unread).toBeHidden();
  const mine = log.locator('li').last();
  await expect(mine).toHaveText('나그네 여기 있어요');
  await expect(mine).toBeInViewport({ ratio: 1 });
  const system = { type: 'Chat', channel: Channel.System, id: 0, name: '' } as const;
  server.broadcast({ ...system, text: '명령의 답' });
  await expect(page.getByText('명령의 답')).toBeInViewport({ ratio: 1 });
  await expect(unread).toBeHidden();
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

test('서버를 다시 켜는 동안 이유가 남고, 접속되면 지운다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.down = true;
  server.kickAll(KickReason.Shutdown, '서버를 다시 시작합니다.');
  const status = page.locator('.overlay');
  for (const attempt of [1, 2, 3]) {
    await expect(status).toHaveText(
      `서버를 다시 시작합니다. 저절로 다시 접속하고 있습니다. (${attempt}번째 시도)`,
    );
  }
  server.down = false;
  await waitOnline(page);
  await expect(status).toBeHidden();
  server.dropAll();
  await expect(status).toContainText('연결이 끊겨 다시 접속하고 있습니다.');
});

test('다른 곳에서 접속하면 멈추고, 누르면 여기서 다시 접속한다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.kickAll(KickReason.Replaced, '다른 곳에서 접속했습니다');
  await expect(page.getByRole('status')).toContainText('다른 곳에서 접속했습니다');
  await page.waitForTimeout(2500);
  expect(server.received.filter(({ type }) => type === 'Hello')).toHaveLength(1);
  await page.getByRole('button', { name: '여기서 다시 접속' }).click();
  await waitOnline(page);
});

test('지도는 칸마다 그 땅의 색으로 칠한다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  // 구역의 테두리와 사람들의 점이 없는 강가.
  const [left, top, size] = [186, 66, 32];
  const painted = () =>
    page.locator('.minimap canvas').evaluate((canvas: HTMLCanvasElement, area) => {
      const { data } = canvas.getContext('2d')!.getImageData(...area);
      const hex = (at: number) => data[at]!.toString(16).padStart(2, '0');
      return Array.from({ length: data.length / 4 }, (_, i) => `#${hex(i * 4)}${hex(i * 4 + 1)}${hex(i * 4 + 2)}`);
    }, [left, top, size, size] as const);
  const colors = Array.from({ length: size * size }, (_, i) => map.tile(left + (i % size), top + Math.floor(i / size))!.color);
  expect(new Set(colors).size).toBeGreaterThan(5);
  await expect.poll(painted).toEqual(colors);
});

test('터치 화면에서는 키보드가 있어야 걸을 수 있다고 알린다', async ({ browser, server }) => {
  const viewport = { width: 360, height: 640 };
  const page = await open(browser, server, { viewport, isMobile: true, hasTouch: true });
  await page.getByRole('button', { name: '키보드가 있어요' }).click();
  await start(page, '여덟글자긴닉네임');
  await expect(page.getByText('키보드가 있어야 걸을 수 있습니다.')).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole('region', { name: '도움말' })).toBeHidden();
});

test('너비 360px에서도 겹치거나 넘치지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server, { viewport: { width: 360, height: 640 } });
  await expect(page.getByRole('button', { name: '시작', exact: true })).toBeInViewport({ ratio: 1 });
  await start(page, '여덟글자긴닉네임');
  await say(page, '가'.repeat(100));
  await expect(page.getByRole('log')).toContainText('가가');
  const [me, minimap, chat, skills] = await Promise.all(
    ['.side', '.minimap', '.chat', '.skills'].map(async (selector) => {
      const { x, y, width, height } = (await page.locator(selector).boundingBox())!;
      return { left: x, top: y, right: x + width, bottom: y + height };
    }),
  );
  for (const box of [me!, minimap!, chat!, skills!]) {
    expect(box.left).toBeGreaterThanOrEqual(0);
    expect(box.right).toBeLessThanOrEqual(360);
    expect(box.bottom).toBeLessThanOrEqual(640);
  }
  expect(me!.right).toBeLessThanOrEqual(minimap!.left);
  expect(chat!.bottom).toBeLessThanOrEqual(skills!.top);
  // 가운데의 내 캐릭터 주변은 비워 둔다.
  expect(Math.max(me!.bottom, minimap!.bottom)).toBeLessThan(260);
  expect(chat!.top).toBeGreaterThan(380);
});
