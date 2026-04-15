import { type Page, expect } from '@playwright/test';
import monsterData from '../../shared/data/monsters.json' with { type: 'json' };
import { skillsOf } from '../src/game/data';
import { Dir } from '../src/net/protocol';
import type { FakeServer } from './support/fake-server';
import { open, start, test } from './support/mock-page';
import { self } from './support/player';

const INK_DROP = 1;
const GOBLIN = 4;
const KATANA = 2;
/** 동쪽 문 밖의 길. */
const FIELD = { x: 160, y: 128 };

const target = (page: Page) => page.evaluate(() => window.__game!.target);
const stats = (page: Page) => page.evaluate(() => window.__game!.stats!);
const sent = (server: FakeServer, type: string) =>
  server.received.filter((msg) => msg.type === type);

test.beforeEach(({ server }) => {
  Object.assign(server.spawn, FIELD);
});

test('Space를 누르고 있으면 가까운 몬스터를 잡고 경험치를 얻는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const id = server.addMonster(INK_DROP, FIELD.x + 1, FIELD.y);
  await start(page, '나그네');
  await page.keyboard.down('Space');
  await expect.poll(() => target(page)).toBe(id);
  await expect(page.getByLabel('대상')).toContainText('먹물 토끼Lv.2');
  const { level, hp, def } = monsterData.monsters.find((monster) => monster.id === INK_DROP)!;
  const exp = 5 + 3 * level;
  await expect.poll(async () => (await stats(page)).exp, { timeout: 15_000 }).toBe(exp);
  await page.keyboard.up('Space');
  expect(await target(page)).toBeNull();
  await expect(page.getByLabel('대상')).toBeHidden();
  await expect(page.getByRole('meter', { name: '경험치' })).toHaveAttribute(
    'aria-valuenow',
    String(exp * 5),
  );
  // 이보다 더 보냈으면 공격 간격을 지키지 않은 것이다.
  const { atk } = await stats(page);
  expect(sent(server, 'Attack')).toHaveLength(Math.ceil(hp / (atk - def)));
});

test('걸으면서 때려도 걸음이 끊기지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  for (let i = 1; i <= 8; i++) server.addMonster(GOBLIN, FIELD.x + i, FIELD.y - 1);
  await start(page, '나그네');
  await page.keyboard.down('Space');
  await page.keyboard.down('ArrowRight');
  await expect.poll(async () => (await self(page)).x, { timeout: 3500 }).toBeGreaterThanOrEqual(168);
  await page.keyboard.up('ArrowRight');
  await page.keyboard.up('Space');
  expect(sent(server, 'Attack').length).toBeGreaterThanOrEqual(2);
});

test('Tab, 마우스, Esc로 대상을 고르고 푼다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const near = server.addMonster(INK_DROP, FIELD.x + 2, FIELD.y);
  const far = server.addMonster(GOBLIN, FIELD.x - 4, FIELD.y);
  await start(page, '나그네');
  await expect.poll(() => page.evaluate(() => window.__game!.entities.length)).toBe(2);
  // 한 번 그린 뒤라야 화면에 보이는 것을 고를 수 있다.
  await expect(page.getByLabel('지도').first()).toContainText('초급 사냥터');
  const pressed = async (key: string) => {
    await page.keyboard.press(key);
    return target(page);
  };
  expect([await pressed('Tab'), await pressed('Tab'), await pressed('Tab')]).toEqual([near, far, near]);
  expect(await pressed('Escape')).toBeNull();

  // 화면 가운데가 내 칸이고, 이 창에서는 한 칸이 32픽셀이다.
  await page.mouse.click(480 - 4 * 32, 320 - 8);
  expect(await target(page)).toBe(far);
  await page.mouse.click(480, 320 + 5 * 32);
  expect(await target(page)).toBe(far);

  await page.keyboard.press('Space');
  await expect(page.getByText('고른 몬스터가 멀리 있습니다.')).toBeVisible();
  expect(sent(server, 'Attack')).toEqual([]);
});

test('스킬은 자판과 단추로 쓰고, 재사용 대기와 배우지 않은 것을 보여 준다', async ({ browser, server }) => {
  const page = await open(browser, server);
  // 카타나의 스킬은 바라보는 쪽으로 나간다. 접속하면 아래를 보고 선다.
  const id = server.addMonster(GOBLIN, FIELD.x, FIELD.y + 1);
  server.afflict(id, 'stun', 1, 60_000);
  await start(page, '나그네');
  const [draw] = skillsOf(KATANA);
  const slot = page.getByRole('button', { name: /^발도/ });
  await expect(page.getByRole('button', { name: /^그림자 걸음/ })).toHaveAccessibleName(
    /잠김, 10레벨에 열림$/,
  );

  await slot.click();
  await expect(slot).toHaveAccessibleName(`발도, 마력 ${draw!.mp}, 재사용 대기 중`);
  expect(sent(server, 'Skill')).toEqual([{ type: 'Skill', skill: draw!.id, target: id }]);
  await page.keyboard.press('1');
  await expect(page.getByText('아직 쓸 수 없습니다.')).toBeVisible();
  await page.keyboard.press('Numpad3');
  await expect(page.getByText('아직 열리지 않은 스킬입니다.')).toBeVisible();
  // 단추를 누른 뒤의 Space는 그 단추가 아니라 공격이다.
  await page.keyboard.press('Space');
  await expect.poll(() => sent(server, 'Attack').length).toBe(1);
  expect(sent(server, 'Skill')).toHaveLength(1);

  await expect(slot).toHaveAccessibleName(`발도, 마력 ${draw!.mp}`, { timeout: 6000 });
  await page.keyboard.press('Digit1');
  await expect.poll(() => sent(server, 'Skill').length).toBe(2);
});

test('카타나의 스킬은 바라보는 쪽으로만 나가고, 옆의 몬스터는 돌아서야 맞는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const id = server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  server.afflict(id, 'stun', 1, 60_000);
  await start(page, '나그네');
  const [draw, flurry] = skillsOf(KATANA);
  const slot = page.getByRole('button', { name: /^발도/ });
  expect((await self(page)).dir).toBe(Dir.Down);

  // 옆에 있는 몬스터는 골라 두어도 맞지 않는다. 돌아서지 않고 보던 쪽의 허공에 쓴다.
  await page.keyboard.press('Tab');
  await expect.poll(() => target(page)).toBe(id);
  await expect(slot).toHaveAccessibleName(`발도, 마력 ${draw!.mp}, 바라보는 쪽에 대상 없음`);
  await expect(slot).toHaveClass(/miss/);
  await expect(slot).toHaveAttribute('aria-disabled', 'false');
  await page.keyboard.press('Digit1');
  await expect.poll(() => sent(server, 'Skill')).toEqual([{ type: 'Skill', skill: draw!.id, target: 0 }]);
  await expect(slot).toHaveAccessibleName(/재사용 대기 중$/);
  expect(await self(page)).toMatchObject({ dir: Dir.Down, ...FIELD });
  expect((await page.evaluate(() => window.__game!.entities))[0]).toMatchObject({ id, hpPct: 100 });
  expect(await target(page)).toBe(id);

  // 기본 공격은 지금처럼 저절로 돌아서서 때린다.
  await page.keyboard.press('Space');
  await expect.poll(() => sent(server, 'Attack')).toEqual([{ type: 'Attack', target: id }]);
  expect((await self(page)).dir).toBe(Dir.Right);
  await expect(page.getByRole('button', { name: /^연속 베기/ })).toHaveAccessibleName(
    `연속 베기, 마력 ${flurry!.mp}`,
  );
  await page.keyboard.press('Digit2');
  await expect
    .poll(() => sent(server, 'Skill').at(-1))
    .toEqual({ type: 'Skill', skill: flurry!.id, target: id });
  expect((await self(page)).dir).toBe(Dir.Right);
});

test('닿는 몬스터가 없어도 스킬은 허공에 나가고 마력과 재사용 대기를 쓴다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  const [draw] = skillsOf(KATANA);
  const { mp } = await stats(page);
  await page.keyboard.press('Digit1');
  await expect.poll(() => sent(server, 'Skill')).toEqual([{ type: 'Skill', skill: draw!.id, target: 0 }]);
  await expect(page.getByRole('button', { name: /^발도/ })).toHaveAccessibleName(/재사용 대기 중$/);
  await expect.poll(async () => (await stats(page)).mp).toBe(mp - draw!.mp);
  await expect(page.getByText('닿는 곳에 몬스터가 없습니다.')).toBeHidden();
  // 기본 공격은 때릴 것이 있어야 나간다.
  await page.keyboard.press('Space');
  await expect(page.getByText('닿는 곳에 몬스터가 없습니다.')).toBeVisible();
  expect(sent(server, 'Attack')).toEqual([]);
});

test('대상 없이 뛰어드는 스킬을 쓰면 바라보는 쪽으로 미끄러져 간다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.setMember('나그네', { level: 10 });
  const step = skillsOf(KATANA)[2]!;
  await expect(page.getByRole('button', { name: /^그림자 걸음/ })).toHaveAccessibleName(
    `그림자 걸음, 마력 ${step.mp}`,
  );
  await page.keyboard.press('Digit3');
  await expect.poll(() => sent(server, 'Skill')).toEqual([{ type: 'Skill', skill: step.id, target: 0 }]);
  // 대상 옆에 서듯 사거리보다 한 칸 덜 간다.
  await expect
    .poll(() => self(page))
    .toMatchObject({ x: FIELD.x, y: FIELD.y + step.range - 1, dir: Dir.Down });
  // 걸어간 것처럼 이어서 걸을 수 있다.
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await self(page)).x).toBe(FIELD.x + 1);
});

test('여러 번 때리는 스킬은 첫 타에 쓰러뜨려도 타수만큼 숫자를 띄운다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const id = server.addMonster(INK_DROP, FIELD.x, FIELD.y + 1);
  await start(page, '나그네');
  server.setMember('나그네', { level: 30 });
  const flurry = skillsOf(KATANA)[1]!;
  await expect.poll(async () => (await stats(page)).level).toBe(30);
  await page.keyboard.press('Digit2');
  const numbers = () =>
    page.evaluate(() => window.__game!.numbers.filter((text) => /^\d+!$/.test(text)).length);
  await expect.poll(numbers, { intervals: [50] }).toBe(flurry.hits);
  expect(flurry.hits).toBeGreaterThan(1);
  expect(sent(server, 'Skill')).toEqual([{ type: 'Skill', skill: flurry.id, target: id }]);
  await expect.poll(() => page.evaluate(() => window.__game!.entities)).toEqual([]);
});

test('대화 중에는 싸우는 키가 새지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  await start(page, '나그네');
  await page.keyboard.down('Space');
  await expect.poll(() => sent(server, 'Attack').length).toBe(1);
  // 누른 채로 대화를 시작하면 공격도 멈춘다.
  await page.keyboard.press('Enter');
  await page.keyboard.up('Space');
  await page.keyboard.type('1 2 3 하나 qer');
  await page.waitForTimeout(1200);
  await expect(page.getByLabel('대화 입력')).toHaveValue(/1 2 3 하나 qer$/);
  expect(sent(server, 'Attack')).toHaveLength(1);
  expect(sent(server, 'Skill')).toEqual([]);
});

test('쓰러지면 남은 시간과 잃은 경험치를 보이고 마을에서 깨어난다', async ({ browser, server }) => {
  const page = await open(browser, server);
  server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  await start(page, '나그네');
  server.setMember('나그네', { level: 3, exp: 100, hp: 1 });
  await expect(page.locator('.hud')).toHaveClass(/low-hp/);
  await page.keyboard.press('Space');
  const panel = page.getByLabel('쓰러짐');
  await expect(panel).toContainText(/[123]초 뒤 초보자 마을에서 깨어납니다\.잃은 경험치 5/);
  const before = server.received.length;
  await page.keyboard.down('ArrowLeft');
  await page.keyboard.down('Space');
  await page.waitForTimeout(500);
  expect(server.received.slice(before).filter(({ type }) => type !== 'Ping')).toEqual([]);
  await page.keyboard.up('ArrowLeft');
  await page.keyboard.up('Space');
  await expect(panel).toBeHidden({ timeout: 5000 });
  expect(await self(page)).toMatchObject({ dead: false, x: 128, y: 128 });
  const revived = await stats(page);
  expect(revived).toMatchObject({ level: 3, exp: 95, hp: revived.max_hp });
});

test('마을에서는 때리지 않고, 위험한 구역에 들어가면 알린다', async ({ browser, server }) => {
  Object.assign(server.spawn, { x: 128, y: 128 });
  const page = await open(browser, server);
  await start(page, '나그네');
  await page.keyboard.press('Space');
  await expect(page.getByText('안전 구역에서는 공격할 수 없습니다.')).toBeVisible();
  expect(sent(server, 'Attack')).toEqual([]);

  server.warp('나그네', 200, 128);
  await expect(page.getByText('중급 사냥터').first()).toBeVisible();
  await expect(page.getByText('지금 레벨 1에는 위험합니다.')).toBeVisible();
});

test('처음 온 사람에게 걷기, 사냥터, 싸우기를 차례로 알려 준다', async ({ browser, server }) => {
  Object.assign(server.spawn, { x: 150, y: 128 });
  const page = await open(browser, server);
  server.addMonster(INK_DROP, 156, 128);
  await start(page, '나그네');
  const guide = page.getByRole('region', { name: '도움말' });
  await expect(guide).toContainText('방향키나 W A S D');
  await page.keyboard.down('KeyD');
  await expect(guide).toContainText('Space를 누르고 있으면 공격');
  await expect.poll(async () => (await self(page)).x).toBeGreaterThanOrEqual(155);
  await page.keyboard.up('KeyD');
  await page.keyboard.down('Space');
  await expect(guide).toBeHidden({ timeout: 12_000 });
  await page.keyboard.up('Space');
});
