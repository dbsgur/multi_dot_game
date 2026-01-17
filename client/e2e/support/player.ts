import { type Browser, type Page, expect } from '@playwright/test';

/** 사람마다 저장소가 나뉘게 새 컨텍스트에서 연다. */
export async function join(
  browser: Browser,
  nickname: string,
  query = '',
  job = '검사',
): Promise<Page> {
  const context = await browser.newContext({ viewport: { width: 960, height: 640 } });
  const page = await context.newPage();
  await page.goto(`/?debug${query}`);
  await page.getByLabel('닉네임').fill(nickname);
  await page.getByRole('radio', { name: new RegExp(job) }).check();
  await page.getByRole('button', { name: '시작' }).click();
  await waitOnline(page);
  return page;
}

export async function waitOnline(page: Page): Promise<void> {
  await expect.poll(() => page.evaluate(() => window.__game?.transport)).toBeTruthy();
}

export function self(page: Page) {
  return page.evaluate(() => window.__game!.self!);
}

export function entity(page: Page, name: string) {
  return page.evaluate((n) => window.__game!.entities.find((e) => e.name === n) ?? null, name);
}

export async function say(page: Page, text: string): Promise<void> {
  await page.keyboard.press('Enter');
  await page.keyboard.type(text);
  await page.keyboard.press('Enter');
}
