import { type Browser, type Page, expect } from '@playwright/test';

/** 사람마다 저장소가 나뉘게 새 컨텍스트에서 연다. */
export async function join(
  browser: Browser,
  nickname: string,
  query = '',
  weapon?: string,
): Promise<Page> {
  const context = await browser.newContext({ viewport: { width: 960, height: 640 } });
  const page = await context.newPage();
  await page.goto(`/?debug${query}`);
  await start(page, nickname, weapon);
  return page;
}

/** 처음 화면에서 새 캐릭터로 시작한다. `weapon`은 화면에 보이는 무기 이름. */
export async function start(page: Page, nickname: string, weapon = '카타나'): Promise<void> {
  await page.getByLabel('닉네임').fill(nickname);
  await page.getByRole('radio', { name: new RegExp(`^${weapon}`) }).check();
  await page.getByRole('button', { name: '시작', exact: true }).click();
  await waitOnline(page);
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
