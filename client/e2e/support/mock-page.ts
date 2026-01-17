import {
  type Browser,
  type BrowserContext,
  type BrowserContextOptions,
  type Page,
  test as base,
} from '@playwright/test';
import { MockServer } from './mock-server';
import { waitOnline } from './player';

/** 서버 없이 화면만 시험한다. */
export const test = base.extend<{ server: MockServer }>({
  server: async ({}, use) => {
    const server = new MockServer();
    await use(server);
    server.stop();
  },
});

export async function open(
  browser: Browser,
  server: MockServer,
  options: BrowserContextOptions = {},
): Promise<Page> {
  const viewport = { width: 960, height: 640 };
  return openTab(await browser.newContext({ viewport, ...options }), server);
}

export async function openTab(context: BrowserContext, server: MockServer): Promise<Page> {
  const page = await context.newPage();
  await server.attach(page);
  await page.goto('/?debug');
  return page;
}

export async function start(page: Page, nickname: string): Promise<void> {
  await page.getByLabel('닉네임').fill(nickname);
  await page.getByRole('button', { name: '시작' }).click();
  await waitOnline(page);
}
