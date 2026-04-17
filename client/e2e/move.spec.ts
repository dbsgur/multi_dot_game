import { type Page, expect } from '@playwright/test';
import { SKILL_KEYS, WEAPONS, isMove, skillsOf } from '../src/game/data';
import { DELTA } from '../src/game/motion';
import { strideDir, strideEnd } from '../src/game/stride';
import { isInTown } from '../src/game/zones';
import { Dir } from '../src/net/protocol';
import type { FakeServer } from './support/fake-server';
import { open, start, test } from './support/mock-page';
import { self } from './support/player';
import { map } from './support/walker';

const NAME = '나그네';
/** Z를 누르는 열째 칸. */
const MOVE = 9;
const BLOCKED_TEXT = '막혀 있어 갈 수 없습니다.';

const moveOf = (kind: number) => skillsOf(kind)[MOVE]!;
const slot = (page: Page) => page.locator('.slots.skills .slot').nth(MOVE);
const cast = (server: FakeServer) => server.received.filter((msg) => msg.type === 'Skill');
const stats = (page: Page) => page.evaluate(() => window.__game!.stats!);
const walkable = (x: number, y: number) => map.isWalkable(x, y);

/**
 * 사냥터에서 `dir` 쪽으로 꼭 `free`칸만 비어 있고 그다음 칸이 막힌 자리. 접속하면 아래를 보고 서므로
 * `dir`이 아래면 앞이, 위면 등 뒤가 막힌 자리다.
 */
function spotBefore(dir: number, free: number): { x: number; y: number } {
  const [dx, dy] = DELTA[dir]!;
  for (let y = 100; y < 160; y++) {
    for (let x = 160; x < 260; x++) {
      const way = Array.from({ length: free + 2 }, (_, i) => ({ x: x + dx * i, y: y + dy * i }));
      const open = way.slice(0, -1).every((at) => walkable(at.x, at.y) && !isInTown(at.x, at.y));
      const end = way.at(-1)!;
      if (open && !walkable(end.x, end.y)) return { x, y };
    }
  }
  throw new Error(`no spot with ${free} free tiles`);
}

/** 위아래로 일곱 칸씩 비어 있는 사냥터의 자리. */
function openSpot(): { x: number; y: number } {
  for (let y = 100; y < 160; y++) {
    for (let x = 160; x < 260; x++) {
      const column = Array.from({ length: 15 }, (_, i) => y - 7 + i);
      if (column.every((row) => walkable(x, row) && !isInTown(x, row))) return { x, y };
    }
  }
  throw new Error('no open spot');
}

test.beforeEach(({ server }) => {
  Object.assign(server.newcomer, { level: 30 });
});

for (const { id, name } of WEAPONS) {
  const skill = moveOf(id);
  const back = skill.shape === 'backstep';

  test(`${name}의 ${skill.name}: Z를 누르면 ${back ? '보던 쪽을 본 채 뒤로' : '바라보는 쪽으로'} ${skill.size}칸 간다`, async ({
    browser,
    server,
  }) => {
    const from = openSpot();
    Object.assign(server.spawn, from);
    const page = await open(browser, server);
    const errors: string[] = [];
    page.on('pageerror', ({ message }) => errors.push(message));
    await start(page, NAME, name);
    expect(isMove(skill)).toBe(true);
    expect(await self(page)).toMatchObject({ ...from, dir: Dir.Down });
    const { mp } = await stats(page);
    await expect(slot(page)).toHaveAccessibleName(`${skill.name}, 마력 ${skill.mp}`);

    await page.keyboard.press('KeyZ');
    await expect.poll(() => cast(server)).toEqual([{ type: 'Skill', skill: skill.id, target: 0 }]);
    // 접속하면 아래를 보고 선다. 활만 그 반대인 위로 간다.
    const to = { x: from.x, y: from.y + (back ? -skill.size : skill.size) };
    await expect.poll(() => self(page)).toMatchObject({ ...to, dir: Dir.Down });
    await expect.poll(async () => (await self(page)).shownY).toBe(to.y);
    await expect.poll(async () => (await stats(page)).mp).toBe(mp - skill.mp);
    await expect(slot(page)).toHaveAccessibleName(/재사용 대기 중$/);
    expect(errors).toEqual([]);
  });
}

test('벽 앞에서 멈추고, 벽 너머로 넘어가지 않는다', async ({ browser, server }) => {
  const katana = WEAPONS.find(({ key }) => key === 'katana')!;
  const skill = moveOf(katana.id);
  const from = spotBefore(Dir.Down, 2);
  Object.assign(server.spawn, from);
  const page = await open(browser, server);
  await start(page, NAME, katana.name);
  expect(skill.size).toBeGreaterThan(2);
  await page.keyboard.press('KeyZ');
  await expect.poll(() => cast(server).length).toBe(1);
  await expect.poll(() => self(page)).toMatchObject({ x: from.x, y: from.y + 2, dir: Dir.Down });
  // 이제 바로 앞이 벽이다. 재사용이 끝나도 나가지 않는다.
  await expect(slot(page)).toHaveAccessibleName(/막혀 있음/);
});

test('활은 등 뒤가 벽이면 그 앞에서 멈춘다', async ({ browser, server }) => {
  const bow = WEAPONS.find(({ key }) => key === 'bow')!;
  const skill = moveOf(bow.id);
  const from = spotBefore(Dir.Up, 1);
  Object.assign(server.spawn, from);
  const page = await open(browser, server);
  await start(page, NAME, bow.name);
  expect(strideDir(skill, Dir.Down)).toBe(Dir.Up);
  await page.keyboard.press('KeyZ');
  await expect.poll(() => self(page)).toMatchObject({ x: from.x, y: from.y - 1, dir: Dir.Down });
});

test('바로 앞이 막혀 있으면 나가지 않고 알리며, 마력과 재사용을 쓰지 않는다', async ({ browser, server }) => {
  const glaive = WEAPONS.find(({ key }) => key === 'glaive')!;
  const skill = moveOf(glaive.id);
  const from = spotBefore(Dir.Down, 0);
  Object.assign(server.spawn, from);
  const page = await open(browser, server);
  await start(page, NAME, glaive.name);
  const { mp } = await stats(page);
  await expect(slot(page)).toHaveAccessibleName(`${skill.name}, 마력 ${skill.mp}, 막혀 있음`);
  await expect(slot(page)).toHaveClass(/far/);
  await page.keyboard.press('KeyZ');
  await expect(page.getByText(BLOCKED_TEXT)).toBeVisible();
  await page.waitForTimeout(900);
  expect(cast(server)).toEqual([]);
  expect(await self(page)).toMatchObject(from);
  expect((await stats(page)).mp).toBe(mp);

  // 서버도 같은 까닭으로 거절하고 아무것도 쓰지 않는다.
  server.actAs(NAME, { type: 'Skill', skill: skill.id, target: 0 });
  await page.waitForTimeout(300);
  expect(await self(page)).toMatchObject(from);
  expect((await stats(page)).mp).toBe(mp);
  expect(await page.evaluate((key) => window.__game!.cooldowns[key], skill.id)).toBeUndefined();
});

test('마을 안에서도 쓰고, 걸어서 돌아선 쪽으로 간다', async ({ browser, server }) => {
  const staff = WEAPONS.find(({ key }) => key === 'staff')!;
  const skill = moveOf(staff.id);
  const page = await open(browser, server);
  await start(page, NAME, staff.name);
  const from = await self(page);
  expect(isInTown(from.x, from.y)).toBe(true);
  await page.keyboard.press('ArrowRight');
  await expect.poll(() => self(page)).toMatchObject({ x: from.x + 1, y: from.y, dir: Dir.Right });
  await page.waitForTimeout(400);
  const to = strideEnd(skill, { x: from.x + 1, y: from.y }, Dir.Right, walkable)!;
  expect(to.x - from.x).toBeGreaterThan(1);
  await slot(page).click();
  await expect.poll(() => cast(server)).toEqual([{ type: 'Skill', skill: skill.id, target: 0 }]);
  await expect.poll(() => self(page)).toMatchObject({ ...to, dir: Dir.Right });
});

test('열째 칸에는 Z가 적혀 있고 카드에 몇 칸을 가는지 적는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME, '활');
  const skill = moveOf(WEAPONS.find(({ key }) => key === 'bow')!.id);
  await expect(page.locator('.slots.skills .slot')).toHaveCount(SKILL_KEYS.length);
  await expect(slot(page).locator('.slot-key')).toHaveText('Z');
  await expect(slot(page)).toHaveAttribute('aria-keyshortcuts', 'Z');
  await slot(page).hover();
  const card = page.locator('.skill-card');
  await expect(card.locator('kbd')).toHaveText('Z');
  await expect(card).toContainText(skill.name);
  await expect(card).toContainText(skill.desc);
  await expect(card).toContainText(`마력 ${skill.mp} · 재사용 ${skill.cooldown_ms / 1000}초 · 뒤로 ${skill.size}칸 이동`);
});
