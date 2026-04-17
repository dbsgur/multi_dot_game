import { type Page, expect } from '@playwright/test';
import { KickReason } from '../src/net/protocol';
import { open, openTab, start, test } from './support/mock-page';
import { say, waitOnline } from './support/player';

const NAME = '나그네';
const account = (page: Page) => page.getByRole('dialog', { name: '내 계정' });
const saved = (page: Page) =>
  page.evaluate(() => JSON.parse(localStorage.getItem('character') ?? 'null') as unknown);

async function register(page: Page): Promise<void> {
  await account(page).getByLabel('아이디').fill('wanderer');
  await account(page).getByLabel('비밀번호', { exact: true }).fill('long enough');
  await account(page).getByRole('button', { name: '가입하기' }).click();
  await expect(account(page).getByRole('status')).toContainText('가입했습니다.');
}

/** 틀린 까닭이 누른 단추 바로 아래에 보인다. */
async function expectRightBelow(page: Page, button: string, why: string): Promise<void> {
  const message = account(page).getByRole('alert');
  await expect(message).toHaveText(why);
  await expect(message).toBeInViewport({ ratio: 1 });
  const above = await account(page).getByRole('button', { name: button, exact: true }).boundingBox();
  const gap = (await message.boundingBox())!.y - (above!.y + above!.height);
  expect(gap).toBeGreaterThanOrEqual(0);
  expect(gap).toBeLessThan(16);
}

test('게임 안에서 가입해도 접속은 그대로이고, 다시 접속할 때 새 토큰을 쓴다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('p');
  await expect(account(page)).toContainText('지금은 이 브라우저에서만 이어집니다.');
  // 글을 쓰는 칸에서는 게임 키가 먹지 않는다.
  await account(page).getByLabel('아이디').click();
  await page.keyboard.type('hip');
  await expect(account(page)).toBeVisible();
  await account(page).getByRole('button', { name: '가입하기' }).click();
  await expect(account(page).getByRole('alert')).toHaveText('아이디는 영문 소문자, 숫자, _로 4~16자여야 합니다.');
  await register(page);
  await expect(account(page)).toContainText('아이디 wanderer');
  expect(server.received.filter(({ type }) => type === 'Hello')).toHaveLength(1);
  const { token } = server.api.accounts[0]!;
  expect(await saved(page)).toMatchObject({ token, account: 'wanderer' });

  server.dropAll();
  await expect
    .poll(() => server.received.filter(({ type }) => type === 'Hello').at(-1), { timeout: 10_000 })
    .toMatchObject({ token });
  await waitOnline(page);
});

test('서버의 오류 문구를 그대로 보여 준다', async ({ browser, server }) => {
  Object.assign(server.api.create('먼저', 1), { id: 'wanderer', password: 'x' });
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('p');
  await account(page).getByLabel('아이디').fill('wanderer');
  await account(page).getByLabel('비밀번호', { exact: true }).fill('long enough');
  await page.keyboard.press('Enter');
  await expect(account(page).getByRole('alert')).toHaveText('이미 쓰고 있는 아이디입니다.');
  await expect(account(page).getByLabel('비밀번호', { exact: true })).toHaveValue('long enough');
});

test('5레벨이 되면 싸움이 끝난 뒤 한 번만 가입을 권한다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  server.setMember(NAME, { level: 5 });
  const ask = page.getByText('가입하면 이 캐릭터 그대로 다른 컴퓨터에서도 이어 할 수 있습니다.');
  await expect(ask).toBeVisible();
  await page.getByRole('button', { name: '가입하기' }).click();
  await expect(account(page)).toBeVisible();
  await expect(ask).toBeHidden();
  await page.reload();
  await page.getByRole('button', { name: '이어하기' }).click();
  await waitOnline(page);
  await page.waitForTimeout(1000);
  await expect(ask).toHaveCount(0);
});

test('비밀번호를 바꾸고 로그아웃한 뒤 새 비밀번호로 들어온다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('p');
  await register(page);
  await account(page).getByRole('button', { name: '비밀번호 바꾸기' }).click();
  const old = account(page).getByLabel('지금 비밀번호', { exact: true });
  const next = account(page).getByLabel('새 비밀번호', { exact: true });
  await expect(old).toHaveAttribute('autocomplete', 'current-password');
  await expect(next).toHaveAttribute('autocomplete', 'new-password');
  await old.fill('wrong');
  await next.fill('even longer');
  await page.keyboard.press('Enter');
  await expectRightBelow(page, '바꾸기', '지금 비밀번호가 맞지 않습니다.');
  await expect(old).toBeFocused();
  await old.fill('long enough');
  await page.keyboard.press('Enter');
  await expect(account(page).getByRole('status')).toHaveText('비밀번호를 바꿨습니다.');

  await account(page).getByRole('button', { name: '로그아웃' }).click();
  // 아이디를 채워 두고 비밀번호만 묻는다.
  await expect(page.getByLabel('아이디')).toHaveValue('wanderer');
  await expect(page.getByLabel('비밀번호', { exact: true })).toBeFocused();
  expect(await saved(page)).toBeNull();
  await page.getByLabel('비밀번호', { exact: true }).fill('even longer');
  await page.keyboard.press('Enter');
  await waitOnline(page);
});

test('다른 창에서 가입하고 로그아웃했으면, 게스트로 남은 옛 창은 로그인하라고 알린다', async ({ browser, server }) => {
  const page = await open(browser, server, { viewport: { width: 1024, height: 640 } });
  await start(page, NAME);
  const old = await openTab(page.context(), server);
  await expect(old.locator('.resume')).toContainText('게스트');
  await page.keyboard.press('p');
  await register(page);
  await account(page).getByRole('button', { name: '로그아웃' }).click();
  await expect(page.getByLabel('아이디')).toHaveValue('wanderer');

  await old.getByRole('button', { name: '이어하기' }).click();
  const why = old.getByRole('alert');
  await expect(why).toHaveText(`${NAME} 캐릭터를 찾을 수 없습니다. 가입했다면 아이디로 로그인해 주세요.`);
  await expect(why).toBeInViewport({ ratio: 1 });
  await expect(old.getByLabel('닉네임')).toBeFocused();
  await expect(old.getByRole('button', { name: '이미 아이디가 있어요' })).toBeInViewport({ ratio: 1 });
});

test('같은 브라우저의 다른 창에서 가입하고 비밀번호를 바꿔도 옛 창은 그대로 다시 접속한다', async ({ browser, server }) => {
  const old = await open(browser, server);
  await start(old, NAME);
  const other = await openTab(old.context(), server);
  await other.getByRole('button', { name: '이어하기' }).click();
  await waitOnline(other);
  await expect(old.getByRole('button', { name: '여기서 다시 접속' })).toBeVisible();
  await other.keyboard.press('p');
  await register(other);
  await account(other).getByRole('button', { name: '비밀번호 바꾸기' }).click();
  await account(other).getByLabel('지금 비밀번호', { exact: true }).fill('long enough');
  await account(other).getByLabel('새 비밀번호', { exact: true }).fill('even longer');
  await other.keyboard.press('Enter');
  await expect(account(other).getByRole('status')).toHaveText('비밀번호를 바꿨습니다.');

  const hellos = () => server.received.filter(({ type }) => type === 'Hello');
  const before = hellos().length;
  await old.getByRole('button', { name: '여기서 다시 접속' }).click();
  await waitOnline(old);
  await expect(other.getByRole('button', { name: '여기서 다시 접속' })).toBeVisible();
  // 두 창이 서로 밀어내며 되풀이 접속하지 않는다.
  await old.waitForTimeout(2500);
  expect(hellos()).toHaveLength(before + 1);
  await old.keyboard.press('p');
  await expect(account(old)).toContainText('아이디 wanderer');
});

test('다른 기기에서 토큰이 무효가 되면 아이디를 채운 로그인 화면으로 간다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('p');
  await register(page);
  const { token } = server.api.accounts[0]!;
  server.api.accounts[0]!.token = 'changed elsewhere';
  server.kickAll(KickReason.BadToken, '');
  await expect(page.getByRole('alert')).toHaveText('로그인이 풀렸습니다. 다시 로그인해 주세요.');
  await expect(page.getByLabel('아이디')).toHaveValue('wanderer');
  await expect(page.getByLabel('비밀번호', { exact: true })).toBeFocused();
  // 가입하며 받은 토큰으로 한 번만 더 접속해 본다.
  const hellos = server.received.filter(({ type }) => type === 'Hello');
  expect(hellos).toHaveLength(2);
  expect(hellos.at(-1)).toMatchObject({ token });
});

test('탈퇴는 되돌릴 수 없다고 알리고 비밀번호를 확인한다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('p');
  await register(page);
  await account(page).getByRole('button', { name: '탈퇴' }).click();
  await expect(account(page)).toContainText('바로 지워지고 되돌릴 수 없습니다.');
  const password = account(page).getByLabel('비밀번호 확인', { exact: true });
  await password.fill('wrong');
  const submit = account(page).getByRole('button', { name: '캐릭터와 계정 지우기' });
  await submit.click();
  await expectRightBelow(page, '캐릭터와 계정 지우기', '지금 비밀번호가 맞지 않습니다.');
  expect(server.api.accounts).toHaveLength(1);
  await password.fill('long enough');
  await submit.click();
  await expect(page.getByRole('alert')).toHaveText('캐릭터와 계정을 지웠습니다. 함께해 주셔서 고맙습니다.');
  expect(await saved(page)).toBeNull();
  expect(server.api.accounts).toHaveLength(0);
});

test('다른 기기에서 탈퇴하면 여기서도 처음 화면으로 간다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  server.kickAll(KickReason.Deleted, '');
  await expect(page.getByRole('alert')).toHaveText('캐릭터와 계정을 지웠습니다. 함께해 주셔서 고맙습니다.');
  expect(await saved(page)).toBeNull();
});

test('대화창의 이름을 눌러 차단하고, 목록에서 푼다', async ({ browser, server }) => {
  const [page, other] = [await open(browser, server), await open(browser, server)];
  await start(page, NAME);
  await start(other, '떠돌이');
  await say(other, '시끄러운 말');
  const log = page.getByRole('log');
  await log.getByRole('button', { name: '떠돌이' }).click();
  await page.getByRole('menuitem', { name: '차단하기' }).click();
  await expect(page.getByText('시끄러운 말')).toHaveCount(0);
  await say(other, '들리지 않는 말');
  await expect(other.getByRole('log')).toContainText('들리지 않는 말');
  await expect(page.getByText('들리지 않는 말')).toHaveCount(0);

  await page.keyboard.press('p');
  await account(page).getByRole('button', { name: '차단한 사람 (1)' }).click();
  const list = page.getByRole('dialog', { name: '차단한 사람' });
  await list.getByRole('button', { name: '떠돌이 차단 풀기' }).click();
  await expect(list).toContainText('차단한 사람이 없습니다.');
  await page.keyboard.press('Escape');
  await say(other, '다시 들리는 말');
  await expect(log).toContainText('다시 들리는 말');
});

test('차단한 사람 목록에서 신고해도 차단은 그대로다', async ({ browser, server }) => {
  const [page, other] = [await open(browser, server), await open(browser, server)];
  await start(page, NAME);
  await start(other, '떠돌이');
  await say(other, '나쁜 말');
  await page.getByRole('log').getByRole('button', { name: '떠돌이' }).click();
  await page.getByRole('menuitem', { name: '차단하기' }).click();
  await expect(page.getByText('나쁜 말')).toHaveCount(0);

  await page.keyboard.press('p');
  await account(page).getByRole('button', { name: '차단한 사람 (1)' }).click();
  const list = page.getByRole('dialog', { name: '차단한 사람' });
  await expect(list.locator('li')).toHaveText('떠돌이신고풀기');
  await list.getByRole('button', { name: '떠돌이 신고' }).click();
  await expect(list).toBeHidden();
  const report = page.getByRole('dialog', { name: '신고' });
  await expect(report).toContainText('떠돌이 님을 신고합니다.');
  await expect(report.getByRole('radio', { name: '욕설' })).toBeFocused();
  await report.getByRole('button', { name: '신고하기' }).click();
  await expect(report).toBeHidden();
  await expect(page.getByRole('log')).toContainText('신고를 접수했습니다.');
  expect(server.received.filter(({ type }) => type === 'Report')).toEqual([
    { type: 'Report', name: '떠돌이', reason: 0, text: '' },
  ]);

  await say(other, '들리지 않는 말');
  await expect(other.getByRole('log')).toContainText('들리지 않는 말');
  await expect(page.getByText('들리지 않는 말')).toHaveCount(0);
  await page.keyboard.press('p');
  await expect(account(page).getByRole('button', { name: '차단한 사람 (1)' })).toBeVisible();
});

test('자판만으로 이름을 골라 신고한다', async ({ browser, server }) => {
  const [page, other] = [await open(browser, server), await open(browser, server)];
  await start(page, NAME);
  await start(other, '떠돌이');
  await say(other, '나쁜 말');
  await expect(page.getByRole('log')).toContainText('나쁜 말');
  await page.getByRole('log').focus();
  await page.keyboard.press('ArrowUp');
  await expect(page.getByRole('button', { name: '떠돌이' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menuitem', { name: '차단하기' })).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');

  const report = page.getByRole('dialog', { name: '신고' });
  await expect(report).toContainText('떠돌이 님을 신고합니다.');
  await expect(report.getByRole('radio', { name: '욕설' })).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Tab');
  await page.keyboard.type('같은 말을\n되풀이합니다');
  await report.getByRole('button', { name: '신고하기' }).click();
  await expect(report).toBeHidden();
  expect(server.received.filter(({ type }) => type === 'Report')).toEqual([
    { type: 'Report', name: '떠돌이', reason: 1, text: '같은 말을 되풀이합니다' },
  ]);
  await expect(page.getByRole('log')).toContainText('신고를 접수했습니다.');
});

test('도움말에 모든 키가 있다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('h');
  const help = page.getByRole('dialog', { name: '도움말' });
  for (const key of ['Space', 'Q', 'W', 'E', 'R', 'A', 'S', 'D', 'F', 'G', 'Z', 'X', 'C', 'Tab', 'Esc', 'Enter', 'I', 'T', 'P', 'O', 'H']) {
    await expect(help.getByText(key, { exact: true }).first()).toBeVisible();
  }
  await expect(help).toContainText(
    '5~10, 10~20, 20~30레벨을 한 종류 무기로만 싸우면 그 무기의 스킬이 하나 더 열리고 모두 15% 강해집니다.',
  );
  await expect(help).toContainText(
    '지팡이, 오브, 염주의 스킬은 닿는 몬스터를 저절로 골라 씁니다. 다른 무기의 스킬은 바라보는 쪽으로만 나가, 그쪽에 있는 몬스터만 맞습니다.',
  );
  await expect(help).toContainText('맞힐 몬스터가 없어도 스킬은 바라보는 쪽의 허공에 나가고');
  // 아래의 설명은 밀어서 읽더라도 키는 열자마자 모두 보인다.
  await page.setViewportSize({ width: 1024, height: 640 });
  for (const keys of await help.locator('.keys').all()) await expect(keys).toBeInViewport({ ratio: 1 });
});
