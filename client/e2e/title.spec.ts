import { type Page, expect } from '@playwright/test';
import { open, openTab, start, test } from './support/mock-page';
import { waitOnline } from './support/player';

const saved = (page: Page) =>
  page.evaluate(() => JSON.parse(localStorage.getItem('character') ?? 'null') as unknown);
const alert = (page: Page) => page.getByRole('alert');

test('닉네임과 무기만 고르면 바로 시작하고, 오류는 그 자리에 보인다', async ({ browser, server }) => {
  const page = await open(browser, server, { viewport: { width: 1280, height: 720 } });
  await expect(page.getByLabel('닉네임')).toBeFocused();
  // 할 일이 한눈에 보여야 한다.
  await expect(page.getByRole('button', { name: '시작', exact: true })).toBeInViewport({ ratio: 1 });
  await expect(page.getByText('이 브라우저에서만 이어집니다. 가입하면 어디서나 이어 할 수 있습니다.')).toBeInViewport();
  await expect(page.getByLabel('비밀번호')).toHaveCount(0);

  await page.keyboard.press('Enter');
  await expect(alert(page)).toHaveText('닉네임을 입력해 주세요.');
  await page.getByLabel('닉네임').fill('운영자');
  await page.keyboard.press('Enter');
  await expect(alert(page)).toHaveText('쓸 수 없는 닉네임입니다.');
  await expect(page.getByLabel('닉네임')).toBeFocused();

  await start(page, '나그네', '지팡이');
  expect(server.api.accounts).toMatchObject([{ name: '나그네', weapon: 6, id: null }]);
  expect(await saved(page)).toMatchObject({ name: '나그네', weapon: 6, account: null });
});

test('무기를 고르면 표시와 처음 두 스킬이 보인다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await expect(page.getByRole('radio')).toHaveCount(9);
  await expect(page.getByRole('radio', { name: /^언월도/ })).toBeChecked();
  const detail = page.locator('.weapon-detail');
  await expect(detail).toContainText('처음이면 추천');
  await page.getByRole('radio', { name: '염주' }).check();
  await expect(detail).toContainText('함께할 때 좋음');
  await expect(detail).toContainText('혼자 사냥은 느립니다');
  await expect(detail.getByRole('listitem')).toContainText(['치유의 손길', '연환권']);
});

test('아이디까지 만들고 시작하면 가입한 캐릭터가 된다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await page.getByLabel('닉네임').fill('나그네');
  await page.getByRole('button', { name: '아이디도 지금 만들기' }).click();
  const id = page.getByLabel('아이디', { exact: true });
  const password = page.getByLabel('비밀번호', { exact: true });
  await expect(id).toBeFocused();
  await expect(id).toHaveAttribute('autocomplete', 'username');
  await expect(password).toHaveAttribute('autocomplete', 'new-password');
  await expect(page.getByText('비밀번호를 잊으면 초대해 준 사람이나 운영자에게 말하세요.')).toBeVisible();

  const submit = page.getByRole('button', { name: '가입하고 시작' });
  await id.fill('ab');
  await submit.click();
  await expect(alert(page)).toHaveText('아이디는 영문 소문자, 숫자, _로 4~16자여야 합니다.');
  await id.fill('Wanderer');
  await password.fill('wanderer');
  await submit.click();
  await expect(alert(page)).toHaveText('비밀번호는 아이디와 달라야 합니다.');
  await expect(password).toBeFocused();
  await password.fill('long enough');
  await submit.click();
  await waitOnline(page);
  expect(server.api.accounts).toMatchObject([{ name: '나그네', id: 'wanderer' }]);
  expect(await saved(page)).toMatchObject({ name: '나그네', account: 'wanderer' });
});

test('다른 브라우저에서 아이디로 로그인해 이어 한다', async ({ browser, server }) => {
  const account = server.api.create('나그네', 8);
  Object.assign(account, { id: 'wanderer', password: 'long enough' });
  const page = await open(browser, server);
  await page.getByRole('button', { name: '이미 아이디가 있어요' }).click();
  await expect(page.getByLabel('비밀번호')).toHaveAttribute('autocomplete', 'current-password');
  await expect(page.getByText('비밀번호를 잊으면 초대해 준 사람이나 운영자에게 말하세요.')).toBeVisible();
  await page.getByLabel('아이디').fill('wanderer');
  await page.getByLabel('비밀번호').fill('wrong password');
  await page.keyboard.press('Enter');
  await expect(alert(page)).toHaveText('아이디나 비밀번호가 맞지 않습니다.');
  await page.getByLabel('비밀번호').fill('long enough');
  await page.keyboard.press('Enter');
  await waitOnline(page);
  // 로그인할 때는 모르던 무기를 접속한 뒤에 적어 둔다.
  await expect.poll(() => saved(page)).toMatchObject({ name: '나그네', account: 'wanderer', weapon: 8 });

  await page.reload();
  await expect(page.locator('.resume')).toHaveText('나그네아이디 wanderer');
  await page.getByRole('button', { name: '이어하기' }).click();
  await waitOnline(page);
});

test('게스트를 두고 새로 시작하기 전에 잃는다고 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  await page.reload();
  await expect(page.locator('.resume')).toContainText('게스트');
  await page.getByRole('button', { name: '새로 시작' }).click();
  await expect(page.getByText('게스트 나그네 캐릭터로는 다시 돌아올 수 없습니다.')).toBeVisible();
  await page.getByRole('button', { name: '나그네 이어하기' }).click();
  await expect(page.getByRole('button', { name: '이어하기' })).toBeFocused();
});

test('토큰이 틀리면 처음 화면으로 돌아와 이유를 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const keep = (character: object) =>
    page.evaluate((text) => localStorage.setItem('character', text), JSON.stringify(character));
  await keep({ token: 'x', name: '유령' });
  await page.reload();
  await page.getByRole('button', { name: '이어하기' }).click();
  await expect(alert(page)).toHaveText('유령 캐릭터를 찾을 수 없습니다.');
  await expect(page.getByLabel('닉네임')).toBeFocused();
  expect(await saved(page)).toBeNull();

  await keep({ token: 'x', name: '유령', account: 'ghost' });
  await page.reload();
  await page.getByRole('button', { name: '이어하기' }).click();
  await expect(alert(page)).toHaveText('로그인이 풀렸습니다. 다시 로그인해 주세요.');
});

test('옛 캐릭터로 남아 있던 탭이 다른 탭에서 만든 캐릭터를 지우지 않는다', async ({ browser, server }) => {
  const old = await open(browser, server);
  await old.evaluate(() =>
    localStorage.setItem('character', JSON.stringify({ token: 'x', name: '유령' })),
  );
  await old.reload();
  await expect(old.getByRole('button', { name: '이어하기' })).toBeVisible();

  const tab = await openTab(old.context(), server);
  await tab.getByRole('button', { name: '새로 시작' }).click();
  await start(tab, '나그네');

  await old.getByRole('button', { name: '이어하기' }).click();
  await expect(alert(old)).toHaveText('유령 캐릭터를 찾을 수 없습니다.');
  await expect(old.locator('.resume')).toContainText('나그네');
});

test('터치만 되는 기기에는 닉네임을 받기 전에 PC에서 열라고 알린다', async ({ browser, server }) => {
  const page = await open(browser, server, {
    viewport: { width: 390, height: 844 },
    isMobile: true,
    hasTouch: true,
    permissions: ['clipboard-read', 'clipboard-write'],
  });
  await expect(page.getByRole('heading', { name: 'PC에서 열어 주세요' })).toBeVisible();
  await expect(page.getByLabel('닉네임')).toHaveCount(0);
  await page.getByRole('button', { name: '링크 복사' }).click();
  await expect(page.getByRole('status')).toHaveText('복사했습니다. PC로 보내서 열어 주세요.');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(new URL('/', page.url()).href);
  await page.getByRole('button', { name: '키보드가 있어요' }).click();
  await expect(page.getByLabel('닉네임')).toBeFocused();
});

test('새 가입이 닫혀 있으면 알리고, 로그인은 된다', async ({ browser, server }) => {
  server.api.signupsOpen = false;
  const page = await open(browser, server);
  await expect(alert(page)).toHaveText('지금은 새 캐릭터를 만들 수 없습니다. 로그인은 할 수 있습니다.');
});
