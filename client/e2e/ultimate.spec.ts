import { type Page, expect } from '@playwright/test';
import { SKILLS, WEAPONS, isUltimate } from '../src/game/data';
import type { FakeServer } from './support/fake-server';
import { open, start, test } from './support/mock-page';
import { entity } from './support/player';

const NAME = '나그네';
const GOBLIN = 4;
const ORB = 8;
/** 동쪽 문 밖의 길. */
const FIELD = { x: 160, y: 128 };
const TOWN = { x: 128, y: 128 };
const SIX = { counts: WEAPONS.map(() => 6), band: 0 };
const TWO = { counts: WEAPONS.map(() => 2), band: 0 };

const ultimateOf = (kind: number) => [...SKILLS.values()].find((one) => one.weapon === kind && isUltimate(one))!;
const slot = (page: Page) => page.locator('.slots.skills .slot').nth(8);
const card = (page: Page) => page.locator('.skill-card');
const cast = (server: FakeServer) => server.received.filter((msg) => msg.type === 'Skill');
const statuses = (page: Page) => page.evaluate(() => window.__game!.self!.statuses);
const stats = (page: Page) => page.evaluate(() => window.__game!.stats!);

/** 내 자리에서 `dx`, `dy`만큼 떨어진, 쉽게 쓰러지지 않는 도깨비. */
function sturdy(server: FakeServer, dx: number, dy = 0, hp = 1e6): number {
  const id = server.addMonster(GOBLIN, FIELD.x + dx, FIELD.y + dy);
  Object.assign(server.foes.get(id)!, { hp, maxHp: hp });
  return id;
}

test.beforeEach(({ server }) => {
  Object.assign(server.spawn, FIELD);
  Object.assign(server.newcomer, { level: 30, focus: SIX });
});

for (const { id, name, range } of WEAPONS) {
  const { name: title, hp_left, lasts_ms, power, id: skill } = ultimateOf(id);

  test(`${name}의 필살기 ${title}: 9를 누르면 보이는 몬스터를 여럿 때린다`, async ({ browser, server }) => {
    const page = await open(browser, server);
    const errors: string[] = [];
    page.on('pageerror', ({ message }) => errors.push(message));
    page.on('console', (line) => ['warning', 'error'].includes(line.type()) && errors.push(line.text()));
    // 활의 필살기는 바라보는 쪽의 대상을 노린다. 접속하면 아래를 보고 선다.
    const foes = [sturdy(server, 0, Math.min(range, 2)), sturdy(server, -3, 1), sturdy(server, 4, -2)];
    for (const foe of foes) server.afflict(foe, 'stun', 1, 60_000);
    await start(page, NAME, name);
    const { max_hp, atk } = await stats(page);
    expect(errors).toEqual([]);
    await page.keyboard.press('Digit9');
    await expect.poll(() => cast(server)).toMatchObject([{ skill }]);
    const blow = Math.floor(atk * power * 1.9);
    for (const foe of foes) {
      await expect.poll(() => 1e6 - server.foes.get(foe)!.hp).toBeGreaterThan(blow * 0.9);
    }
    await expect(slot(page)).toHaveAccessibleName(/재사용 대기 중$/);
    // 근접 무기만 체력을 치른다.
    const left = hp_left ? Math.floor(max_hp * hp_left) : max_hp;
    await expect.poll(async () => (await stats(page)).hp).toBe(left);
    expect(await statuses(page)).toEqual(lasts_ms ? ['rain'] : []);
    // 그림이 모두 지나갈 때까지 오류가 없어야 한다.
    await page.waitForTimeout(1600);
    expect(errors).toEqual([]);
  });
}

test('열린 필살기 칸은 금색 테두리이고, 카드에 화면 전체라는 범위와 치르는 체력을 적는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME, '언월도');
  await expect(slot(page)).toHaveClass(/ultimate/);
  await expect(slot(page)).toHaveAccessibleName('천지개벽, 마력 30, 쓰면 체력이 10%로 떨어집니다');
  const border = (index: number) =>
    page.locator('.slots.skills .slot').nth(index).evaluate((cell) => getComputedStyle(cell).borderColor);
  expect(await border(8)).not.toBe(await border(7));

  await slot(page).hover();
  await expect(card(page)).toContainText('천지개벽');
  await expect(card(page)).toContainText('재사용 180초 · 화면 전체');
  await expect(card(page)).toContainText(`지금 피해 ${Math.floor((await stats(page)).atk * 8 * 1.9)} (방어력을 빼기 전)`);
  const warning = card(page).getByText('쓰면 체력이 10%로 떨어집니다', { exact: true });
  const color = (part: typeof warning) => part.evaluate((line) => getComputedStyle(line).color);
  expect(await color(warning)).not.toBe(await color(card(page).locator('.skill-card-facts')));
});

test('독의 비의 카드에는 열 번에 걸친 피해를 적는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME, '오브');
  await slot(page).hover();
  const blow = Math.floor((await stats(page)).atk * 2 * 1.9);
  await expect(card(page)).toContainText(`지금 피해 ${blow} × 10번 (1초마다, 방어력을 빼기 전)`);
  await expect(card(page)).not.toContainText('떨어집니다');
});

test('잠긴 필살기 칸에는 조건과 지금 쌓인 수를 적고, 눌러도 보내지 않는다', async ({ browser, server }) => {
  server.newcomer.focus = TWO;
  const page = await open(browser, server);
  sturdy(server, 2);
  await start(page, NAME, '언월도');
  await expect(slot(page)).not.toHaveClass(/ultimate/);
  await expect(slot(page)).toHaveAccessibleName(/잠김, 전념 6번, 지금 2번\. 환생하며 이어 쌓습니다$/);
  await expect(slot(page).locator('canvas').first()).toBeVisible();
  await slot(page).hover();
  await expect(card(page).locator('.skill-card-lock')).toHaveText('전념 6번\n지금 2번. 환생하며 이어 쌓습니다');
  await expect(card(page)).not.toContainText('지금 피해');
  await page.keyboard.press('Digit9');
  await expect(page.getByText('아직 열리지 않은 스킬입니다.')).toBeVisible();

  // 여섯 번째가 쌓이면 그 자리에서 열린다.
  server.setMember(NAME, { focus: SIX });
  await expect(slot(page)).toHaveClass(/ultimate/);
  await page.keyboard.press('Numpad9');
  await expect.poll(() => cast(server).length).toBe(1);
});

/** 칸과 떠 있는 카드 가운데 화면을 넘거나, 글이 삐져나오거나, 서로 겹친 것의 수. */
function layoutProblems(page: Page) {
  return page.evaluate(() => {
    const box = (element: Element) => element.getBoundingClientRect();
    const slots = [...document.querySelectorAll('.skill-bar .slot')];
    const parts = [...slots, document.querySelector('.skill-card')!];
    const out = parts.filter((part) => {
      const { left, right, top, bottom } = box(part);
      return left < 0 || top < 0 || right > innerWidth || bottom > innerHeight;
    });
    // 글이 카드 밖으로 삐져나와도 카드의 크기는 그대로다.
    const edge = box(document.querySelector('.skill-card')!);
    const spilled = [...document.querySelectorAll('.skill-card *')].filter((line) => box(line).right > edge.right);
    const covered = parts.flatMap((a, i) => parts.slice(i + 1).filter((b) => {
      const [one, two] = [box(a), box(b)];
      return one.left < two.right && two.left < one.right && one.top < two.bottom && two.top < one.bottom;
    }));
    // 좁은 화면에서도 칸의 그림이 통째로 보여야 한다.
    const clipped = [...document.querySelectorAll('.slots.skills .slot')].filter((one) => {
      const [inner, icon] = [box(one), box(one.querySelector('.slot-icon canvas')!)];
      return icon.left < inner.left || icon.right > inner.right || icon.top < inner.top || icon.bottom > inner.bottom;
    });
    return {
      slots: slots.length, out: out.length, spilled: spilled.length, covered: covered.length, clipped: clipped.length,
    };
  });
}

for (const [width, height] of [[960, 600], [700, 800], [360, 740]] as const) {
  test(`${width}x${height}: 열 칸과 필살기, 이동 스킬의 카드가 넘치거나 겹치지 않는다`, async ({ browser, server }) => {
    const page = await open(browser, server, { viewport: { width, height } });
    await start(page, NAME, '오브');
    const fine = { slots: 14, out: 0, spilled: 0, covered: 0, clipped: 0 };
    for (const focus of [TWO, SIX]) {
      server.setMember(NAME, { focus });
      await expect(slot(page)).toHaveClass(focus === SIX ? /ultimate/ : /locked/);
      await slot(page).hover();
      await expect(card(page)).toBeVisible();
      expect(await layoutProblems(page)).toEqual(fine);
    }
    // 맨 끝의 이동 스킬 칸. 카드가 오른쪽으로 넘치기 쉽다.
    const move = page.locator('.slots.skills .slot').nth(9);
    await expect(move.locator('.slot-key')).toHaveText('Z');
    await move.hover();
    await expect(card(page).locator('kbd')).toHaveText('Z');
    expect(await layoutProblems(page)).toEqual(fine);
  });
}

test('보이는 몬스터가 없으면 보내지 않고 알리며, 나타나도 저절로 나가지 않는다', async ({ browser, server }) => {
  // 서버가 때리는 범위 안이지만 이 화면에는 보이지 않는다.
  const page = await open(browser, server, { viewport: { width: 700, height: 600 } });
  sturdy(server, 20);
  await start(page, NAME, '언월도');
  await page.keyboard.press('Digit9');
  await expect(page.getByText('닿는 곳에 몬스터가 없습니다.')).toBeVisible();
  const { hp, max_hp } = await stats(page);
  expect(hp).toBe(max_hp);
  sturdy(server, 3);
  await page.waitForTimeout(900);
  expect(cast(server)).toEqual([]);
  await page.keyboard.press('Digit9');
  await expect.poll(() => cast(server).length).toBe(1);
});

test('독의 비는 걸어도 따라오며 1초마다 때리고, 10초가 지나면 그친다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const near = sturdy(server, 3);
  await start(page, NAME, '오브');
  await page.keyboard.press('Digit9');
  await expect.poll(() => statuses(page)).toEqual(['rain']);
  const lost = () => 1e6 - server.foes.get(near)!.hp;
  const first = lost();
  expect(first).toBeGreaterThan(0);
  // 걸으면서도, 무기를 바꿔 들어도 이어진다.
  const { x } = await page.evaluate(() => window.__game!.self!);
  await page.keyboard.down('ArrowRight');
  await expect.poll(async () => (await page.evaluate(() => window.__game!.self!)).x).toBeGreaterThan(x + 1);
  await page.keyboard.up('ArrowRight');
  const late = sturdy(server, 9);
  await expect.poll(() => lost() / first).toBeGreaterThanOrEqual(4);
  expect(server.foes.get(late)!.hp).toBeLessThan(1e6);
  await expect.poll(() => statuses(page), { timeout: 12_000 }).toEqual([]);
  // 처음 한 번과 그 뒤 아홉 번.
  expect(lost()).toBe(first * 10);
  await page.waitForTimeout(1300);
  expect(lost()).toBe(first * 10);
});

test('비가 내리는 중에 마을로 들어가면 그친다', async ({ browser, server }) => {
  const page = await open(browser, server);
  sturdy(server, 3);
  await start(page, NAME, '오브');
  await page.keyboard.press('Digit9');
  await expect.poll(() => statuses(page)).toEqual(['rain']);
  server.warp(NAME, TOWN.x, TOWN.y);
  await expect.poll(() => statuses(page)).toEqual([]);
});

test('남이 쓴 필살기와 남의 비가 함께 보여도 오류 없이 그린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const errors: string[] = [];
  page.on('pageerror', ({ message }) => errors.push(message));
  const foe = sturdy(server, 2);
  await start(page, NAME);
  for (const { id } of WEAPONS) {
    server.addPlayer(`남${id}`, id, FIELD.x - 4 + id, FIELD.y + 1, { level: 30, focus: SIX });
    server.addPlayer(`비${id}`, ORB, FIELD.x - 4 + id, FIELD.y - 1, { level: 30, focus: SIX });
  }
  for (const { id } of WEAPONS) {
    server.actAs(`남${id}`, { type: 'Skill', skill: ultimateOf(id).id, target: foe });
    server.actAs(`비${id}`, { type: 'Skill', skill: ultimateOf(ORB).id, target: 0 });
  }
  for (const name of ['비1', '비9']) {
    await expect.poll(async () => (await entity(page, name))?.statuses).toEqual(['rain']);
  }
  await page.waitForTimeout(1500);
  // 비를 내리던 사람이 떠나도 이어서 그린다.
  server.broadcast({ type: 'Leave', ids: [server.idOf('비4'), server.idOf('비5')] });
  await page.waitForTimeout(600);
  expect(await page.evaluate(() => window.__game!.fps)).toBeGreaterThan(20);
  expect(errors).toEqual([]);
});

test('마흔 마리를 한꺼번에 쓰러뜨리면 모두 사라지고 얻은 것이 한꺼번에 들어온다', async ({ browser, server }) => {
  const page = await open(browser, server);
  for (let i = 0; i < 40; i++) sturdy(server, (i % 8) + 1, Math.floor(i / 8) - 2, 50);
  await start(page, NAME, '큰 방패');
  await expect.poll(() => page.evaluate(() => window.__game!.entities.length)).toBe(40);
  const { gold } = await stats(page);
  await page.keyboard.press('Digit9');
  await expect.poll(() => page.evaluate(() => window.__game!.entities.length)).toBe(0);
  await expect.poll(async () => (await stats(page)).gold).toBeGreaterThan(gold + 39);
  expect(await page.evaluate(() => window.__game!.self!.dead)).toBe(false);
});
