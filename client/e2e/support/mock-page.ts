import {
  type Browser,
  type BrowserContext,
  type BrowserContextOptions,
  type Page,
  test as base,
} from '@playwright/test';
import { FakeServer } from './fake-server';

export { start } from './player';

/** 서버 없이 화면만 시험한다. */
export const test = base.extend<{ server: FakeServer }>({
  server: async ({ browser }, use) => {
    const server = new FakeServer();
    await use(server);
    server.stop();
    // 열어 둔 화면이 쌓이면 뒤의 시험이 느려진다.
    await Promise.all(browser.contexts().map((context) => context.close()));
  },
});

export async function open(
  browser: Browser,
  server: FakeServer,
  options: BrowserContextOptions = {},
): Promise<Page> {
  const viewport = { width: 960, height: 640 };
  return openTab(await browser.newContext({ viewport, ...options }), server);
}

export async function openTab(context: BrowserContext, server: FakeServer): Promise<Page> {
  const page = await context.newPage();
  await server.attach(page);
  await page.goto('/?debug');
  return page;
}
