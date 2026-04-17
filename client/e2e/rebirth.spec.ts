import { type Page, expect } from '@playwright/test';
import { ITEMS, REBIRTH, WEAPONS } from '../src/game/data';
import { bandOf } from '../src/game/focus';
import { NO_BOONS } from '../src/game/rebirth';
import { HOME_TOWN, SAFE_ZONES, centerOf } from '../src/game/zones';
import { Boon, CooldownKey, Slot } from '../src/net/protocol';
import type { FakeServer } from './support/fake-server';
import { open, start, test } from './support/mock-page';
import { entity, self } from './support/player';

const NAME = '나그네';
const [GLAIVE, KATANA, SHIELD, ORB] = [1, 2, 4, 8];
const COTTON_ROBE = 55;
const GOBLIN = 4;
const TOWN = { x: 128, y: 128 };
/** 동쪽 문 밖의 길. */
const FIELD = { x: 160, y: 128 };

/** `kind` 무기의 `tier`단계 일반 장비. */
const arm = (kind: number, tier = 1) =>
  [...ITEMS.values()].find((item) => item.weapon === kind && item.tier === tier)!.id;
const dialog = (page: Page) => page.getByRole('dialog', { name: '환생' });
const choice = (page: Page, name: string) => dialog(page).getByRole('button', { name: new RegExp(`^${name}`) });
const [next, stop, go] = ['다음', '그만두기', '환생하기'].map(
  (name) => (page: Page) => dialog(page).getByRole('button', { name, exact: true }),
) as [typeof dialog, typeof dialog, typeof dialog];
const sent = (server: FakeServer, type: string) => server.received.filter((msg) => msg.type === type);
const rack = (page: Page) => page.getByRole('group', { name: '무기걸이' }).getByRole('button');
const arms = (page: Page) =>
  rack(page).evaluateAll((cells) => cells.map((cell) => cell.getAttribute('aria-label')!));

/** 확인하는 화면까지 간다. 막 나온 단추는 잠깐 눌리지 않으므로 그만큼 기다린다. */
async function confirm(page: Page, boon: string): Promise<void> {
  await page.keyboard.press('KeyO');
  await choice(page, boon).click();
  await next(page).click();
  await expect(stop(page)).toBeFocused();
  await page.waitForTimeout(550);
}

test('레벨이 모자랄 때만 막히고, 사냥터에서 가방이 가득 차 있어도 끼던 것을 그대로 낀 채 환생한다', async ({ browser, server }) => {
  Object.assign(server.spawn, FIELD);
  server.newcomer.level = 29;
  const page = await open(browser, server);
  await start(page, NAME);
  // 1레벨이 못 끼던 무기와 옷을 끼고, 가방을 가득 채운다.
  server.give(NAME, arm(KATANA, 2), 0, Slot.Main);
  server.take(NAME, arm(KATANA));
  server.give(NAME, 57, 0, Slot.Armor);
  for (let i = 0; i < 30; i++) server.give(NAME, COTTON_ROBE);
  await expect.poll(() => page.evaluate(() => window.__game!.bag.length)).toBe(32);
  const button = page.getByRole('button', { name: '환생', exact: true });
  await expect(button).toBeHidden();

  await page.keyboard.press('KeyO');
  await expect(dialog(page).getByRole('status').first()).toHaveText('30레벨이 되면 환생할 수 있습니다.');
  await choice(page, '이동 속도').click();
  await next(page).click();
  await expect(dialog(page)).toContainText('이동 속도 +0% → +50%');
  await expect(go(page)).toBeDisabled();
  expect(sent(server, 'Rebirth')).toEqual([]);

  // 30레벨이면 마을 밖이어도, 가방이 가득 차 있어도 된다.
  server.setMember(NAME, { level: 30 });
  await expect(button).toBeVisible();
  await expect(go(page)).toBeEnabled();
  await expect(dialog(page)).not.toContainText('30레벨이 되면 환생할 수 있습니다.');
  const parts = dialog(page).locator('dl');
  await expect(parts).toContainText(`돌아가는 곳${HOME_TOWN.name}`);
  await expect(parts).toContainText('끼고 있는 장비는 1레벨이 되어도 그대로 낍니다');
  await page.waitForTimeout(550);
  await go(page).click();

  await expect(page.locator('.me')).toContainText('Lv.1');
  await expect(page.locator('.me')).toContainText('환생 1번');
  await expect(dialog(page)).toBeHidden();
  expect(sent(server, 'Rebirth')).toEqual([{ type: 'Rebirth', boon: Boon.Speed, weapon: 0 }]);
  await expect.poll(() => self(page)).toMatchObject({ ...TOWN, weapon: arm(KATANA, 2) });
  // 벗겨진 것도, 새로 받은 것도 없다.
  const worn = () =>
    page.evaluate(() => window.__game!.bag.filter(({ slot }) => slot !== 0).map(({ item }) => item));
  expect(await page.evaluate(() => window.__game!.bag.length)).toBe(32);
  expect((await worn()).sort((x, y) => x - y)).toEqual([arm(KATANA, 2), 57].sort((x, y) => x - y));
});

test('끝까지 골라 환생하면 1레벨이 되고, 남에게도 이름표가 바뀌어 보인다', async ({ browser, server }) => {
  const other = await open(browser, server);
  await start(other, '이웃');
  Object.assign(server.newcomer, {
    level: 30,
    focus: { counts: WEAPONS.map(({ id }) => (id === KATANA ? 3 : 0)), band: 0 },
  });
  const page = await open(browser, server);
  await start(page, NAME);
  server.give(NAME, arm(KATANA, 3), 0, Slot.Main);
  await expect.poll(async () => (await entity(other, NAME))?.tag).toBe(NAME);

  await page.keyboard.press('KeyO');
  await expect(next(page)).toHaveCount(0);
  await choice(page, '공격력').click();
  await choice(page, '오브').click();
  await expect(dialog(page)).toContainText('오브 공격력 +0% → +10%');
  await choice(page, '카타나').click();
  await next(page).click();
  const parts = dialog(page).locator('dl');
  await expect(parts).toContainText('카타나 공격력 +0% → +10%');
  await expect(parts).toContainText('최대 체력과 방어력 +10%');
  await expect(parts).toContainText('전념: 카타나 3번');
  await expect(parts).toContainText('끼고 있는 장비는 1레벨이 되어도 그대로 낍니다');
  await expect(dialog(page)).toContainText('되돌릴 수 없습니다.');
  await page.waitForTimeout(550);
  await go(page).click();

  await expect(page.locator('.banner')).toContainText('환생 1번째');
  await expect(page.locator('.banner')).toContainText('카타나 공격력 +10%');
  await expect(dialog(page)).toBeHidden();
  expect(sent(server, 'Rebirth')).toEqual([{ type: 'Rebirth', boon: Boon.Power, weapon: KATANA }]);
  await expect(page.locator('.me')).toContainText('환생 1번');
  await expect(page.locator('.me')).toContainText('Lv.1');
  // 30레벨에 들던 무기를 1레벨이 그대로 든다.
  expect((await self(page)).weapon).toBe(arm(KATANA, 3));
  // 전념으로 연 스킬은 남고 레벨로 여는 스킬은 다시 잠긴다.
  await expect(page.getByRole('button', { name: /^간파, 마력/ })).toBeVisible();
  await expect(page.getByRole('button', { name: /^그림자 걸음, .*잠김/ })).toBeVisible();

  await expect.poll(async () => (await entity(other, NAME))?.tag).toBe(`환생1 ${NAME}`);
  expect(await entity(other, NAME)).toMatchObject({ level: 1, weapon: arm(KATANA, 3) });
});

test('바깥의 안전 구역에서 환생하면 초보자 마을로 돌아간다고 미리 알린다', async ({ browser, server }) => {
  Object.assign(server.spawn, centerOf(SAFE_ZONES[1]!));
  server.newcomer.level = 30;
  const page = await open(browser, server);
  await start(page, NAME);
  await confirm(page, '이동 속도');
  await expect(dialog(page).locator('dl')).toContainText(`돌아가는 곳${HOME_TOWN.name}`);
  await go(page).click();
  await expect(page.locator('.banner')).toContainText('환생 1번째');
  await expect.poll(() => self(page)).toMatchObject(TOWN);

  server.setMember(NAME, { level: 30 });
  await confirm(page, '이동 속도');
  await expect(dialog(page).locator('dl')).not.toContainText('돌아가는 곳');
});

test('이동 은혜를 네 번 고르면 네 배로 걷고, 걸음이 거절되어 뒤로 튀지 않는다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, NAME);
  /** 오른쪽을 0.9초 누르고 있는 동안 간 칸 수. */
  const walk = async () => {
    const from = (await self(page)).x;
    await page.keyboard.down('ArrowRight');
    await page.waitForTimeout(900);
    await page.keyboard.up('ArrowRight');
    const member = server.members.get(server.idOf(NAME))!;
    // 떼기 직전에 보낸 걸음까지 서버가 처리하기를 기다린다.
    await page.waitForTimeout(400);
    await expect.poll(async () => (await self(page)).x - member.x).toBe(0);
    return member.x - from;
  };
  const slow = await walk();
  expect(slow).toBeGreaterThanOrEqual(3);
  expect(slow).toBeLessThanOrEqual(4);

  server.setMember(NAME, { boons: { speed: REBIRTH.step_ms.length - 1 } });
  await page.keyboard.press('KeyO');
  await expect(choice(page, '이동 속도')).toContainText('더 빨라질 수 없습니다.');
  await page.keyboard.press('Escape');
  const before = sent(server, 'Step').length;
  const fast = await walk();
  // 처음 한 칸 뒤에는 0.18초를 기다렸다가 0.075초마다 간다.
  expect(fast).toBeGreaterThanOrEqual(8);
  expect(fast).toBeLessThanOrEqual(13);
  // 보낸 걸음이 모두 받아들여졌다.
  expect(sent(server, 'Step').length - before).toBe(fast);
});

test('단추를 거듭 눌러도 확인하기 전에는 환생하지 않고, 한 번만 보낸다', async ({ browser, server }) => {
  server.newcomer.level = 30;
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('KeyO');
  await choice(page, '무기 칸').dblclick();
  // 앞 단추를 누르던 자리에 막 나온 단추가 와도 눌리지 않는다.
  await next(page).dblclick();
  await go(page).click();
  await stop(page).click();
  await expect(go(page)).toBeVisible();

  // 자판으로도 마찬가지다. 초점은 되돌아가는 단추에 있다.
  await page.waitForTimeout(550);
  await stop(page).press('Enter');
  await expect(next(page)).toBeFocused();
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  await expect(stop(page)).toBeFocused();
  await page.waitForTimeout(550);
  await page.keyboard.press('Enter');
  await page.keyboard.press('KeyO');
  await expect(dialog(page)).toBeHidden();
  expect(sent(server, 'Rebirth')).toEqual([]);

  await confirm(page, '무기 칸');
  await go(page).dblclick();
  await expect(page.locator('.banner')).toContainText('무기 칸 3개, 함께 전념 2종류');
  expect(sent(server, 'Rebirth')).toEqual([{ type: 'Rebirth', boon: Boon.Slot, weapon: 0 }]);
});

test('더 고를 수 없는 은혜가 있어도 자판만으로 남은 은혜를 고른다', async ({ browser, server }) => {
  Object.assign(server.newcomer, {
    level: 30,
    boons: { slots: REBIRTH.max_slots, speed: REBIRTH.step_ms.length - 1 },
  });
  const page = await open(browser, server);
  await start(page, NAME);
  await page.keyboard.press('KeyO');
  for (const over of ['무기 칸', '이동 속도']) await expect(choice(page, over)).toBeDisabled();
  await page.keyboard.press('Tab');
  await expect(dialog(page).getByRole('button', { name: '환생 닫기' })).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(choice(page, '스킬 재사용')).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(choice(page, '스킬 재사용')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect(choice(page, '공격력')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(choice(page, '공격력')).toHaveAttribute('aria-pressed', 'true');
  await expect(next(page)).toBeEnabled();
});

test('거절되면 창 안에 이유를 적고 다시 누를 수 있다', async ({ browser, server }) => {
  server.newcomer.level = 30;
  const page = await open(browser, server);
  await start(page, NAME);
  const member = server.members.get(server.idOf(NAME))!;
  await confirm(page, '이동 속도');

  // 화면이 아직 모르는 사이에 서버에서 달라진 것들.
  member.boons = { ...NO_BOONS, speed: REBIRTH.step_ms.length - 1 };
  await go(page).click();
  const message = dialog(page).getByRole('status').last();
  await expect(message).toHaveText('이 은혜는 더 고를 수 없습니다.');
  Object.assign(member, { boons: NO_BOONS, level: 29 });
  await go(page).click();
  await expect(message).toHaveText('30레벨이 되면 환생할 수 있습니다.');

  member.level = 30;
  await go(page).click();
  await expect(page.locator('.banner')).toContainText('이동 속도 +50%');
  await expect(dialog(page)).toBeHidden();
  expect(sent(server, 'Rebirth')).toHaveLength(3);
});

test('무기걸이의 자리는 바꿔 들어도 그대로이고, 누르거나 숫자 키로 바로 든다', async ({ browser, server }) => {
  Object.assign(server.newcomer, { level: 30, focus: { counts: WEAPONS.map(() => 3), band: 0 } });
  const page = await open(browser, server);
  await start(page, NAME);
  // 걸이가 없어도 숫자는 무기의 키다. 없는 자리면 아무 일도 없고, 스킬은 제 키로 나간다.
  await expect(rack(page)).toHaveCount(0);
  await page.keyboard.press('Digit4');
  await page.keyboard.press('KeyR');
  await expect.poll(() => sent(server, 'Skill').length).toBe(1);

  server.setMember(NAME, { boons: { slots: 2 } });
  await expect.poll(() => arms(page)).toEqual(['나무 카타나, 들고 있음', '빈 칸', '빈 칸', '빈 칸']);
  await page.keyboard.press('Digit2');
  await expect(page.getByText('빈 칸입니다. 가방에서 무기를 끼워 주세요.')).toBeVisible();

  // 가방에서 끼우면 열린 빈칸으로 차례로 들어간다.
  server.give(NAME, arm(ORB));
  server.give(NAME, arm(SHIELD));
  await page.keyboard.press('KeyI');
  const bag = page.getByRole('dialog', { name: '가방' });
  for (const kind of [ORB, SHIELD]) {
    await bag.getByRole('button', { name: new RegExp(`^${ITEMS.get(arm(kind))!.name}`) }).click();
    await bag.getByRole('button', { name: '예비로 끼우기' }).click();
    await expect(bag.getByRole('button', { name: '벗기' })).toBeVisible();
  }
  await expect(bag).toContainText('추가 칸에 낌');
  await page.keyboard.press('KeyI');

  const [katana, orb, shield] = [KATANA, ORB, SHIELD].map((kind) => ITEMS.get(arm(kind))!.name);
  const holding = (held: string) =>
    [katana, orb, shield].map((name) => (name === held ? `${name}, 들고 있음` : name)).concat('빈 칸');
  await expect.poll(() => arms(page)).toEqual(holding(katana!));
  for (const [key, held] of [['Digit2', orb], ['Digit3', shield], ['Numpad1', katana], ['Digit2', orb]] as const) {
    await page.keyboard.press(key);
    await expect.poll(() => arms(page)).toEqual(holding(held!));
    await cooled(page);
  }
  await page.keyboard.press('Digit1');
  await expect.poll(() => arms(page)).toEqual(holding(katana!));
  await cooled(page);
  await rack(page).nth(2).click();
  await expect.poll(() => arms(page)).toEqual(holding(shield!));
  expect((await self(page)).weapon).toBe(arm(SHIELD));
  expect(sent(server, 'Skill')).toHaveLength(1);
});

test('무기걸이를 자판으로 눌러 무기를 바꿔도 초점이 그 칸에 남는다', async ({ browser, server }) => {
  Object.assign(server.newcomer, { level: 30, boons: { slots: 1 } });
  const page = await open(browser, server);
  await start(page, NAME);
  server.give(NAME, arm(ORB), 0, Slot.Spare);
  server.give(NAME, arm(SHIELD), 0, Slot.Extra);
  const [katana, orb, shield] = [KATANA, ORB, SHIELD].map((kind) => ITEMS.get(arm(kind))!.name);
  await expect.poll(() => arms(page)).toEqual([`${katana}, 들고 있음`, orb, shield]);
  await rack(page).nth(1).focus();
  await page.keyboard.press('Enter');
  await expect(rack(page).nth(1)).toHaveAccessibleName(`${orb}, 들고 있음`);
  await expect(rack(page).nth(1)).toBeFocused();
  await cooled(page);
  await page.keyboard.press('Shift+Tab');
  await expect(rack(page).nth(0)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(rack(page).nth(0)).toHaveAccessibleName(`${katana}, 들고 있음`);
  await expect(rack(page).nth(0)).toBeFocused();

  // 초점이 다른 곳에 있으면 가져오지 않는다.
  await cooled(page);
  await rack(page).nth(0).blur();
  await rack(page).nth(1).click();
  await expect(rack(page).nth(1)).toHaveAccessibleName(`${orb}, 들고 있음`);
  await expect(rack(page).and(page.locator(':focus'))).toHaveCount(0);
});

test('함께 전념할 자리가 남아 있으면 다른 무기로 바꿔도 공격을 멈추지 않는다', async ({ browser, server }) => {
  Object.assign(server.spawn, FIELD);
  Object.assign(server.newcomer, {
    level: 7,
    boons: { slots: 1 },
    focus: { counts: WEAPONS.map(() => 0), band: bandOf(KATANA) },
  });
  const page = await open(browser, server);
  const foe = server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  server.foes.get(foe)!.hp = 1e6;
  server.afflict(foe, 'stun', 1, 60_000);
  await start(page, NAME);
  server.give(NAME, arm(GLAIVE), 0, Slot.Spare);
  server.give(NAME, arm(ORB), 0, Slot.Extra);
  await expect(rack(page)).toHaveCount(3);
  await page.keyboard.down('Space');
  await expect.poll(() => sent(server, 'Attack').length).toBeGreaterThan(0);

  await page.keyboard.press('Digit2');
  await expect.poll(() => page.evaluate(() => window.__game!.focus.band)).toBe(bandOf(KATANA, GLAIVE));
  await expect(page.getByText(/전념이 끝나고/)).toHaveCount(0);

  // 셋째 종류는 이어 가던 둘을 끝내므로 멈추고 알린다.
  await cooled(page);
  await expect(rack(page).nth(2)).toHaveAccessibleName(/싸우면 전념이 끝남$/);
  await page.keyboard.press('Digit3');
  await expect(page.getByText(/^오브로 싸우면 이어 가던 전념\(언월도, 카타나\)이 모두 끝나고/)).toBeVisible();
  await page.waitForTimeout(1000);
  expect(await page.evaluate(() => window.__game!.focus.band)).toBe(bandOf(KATANA, GLAIVE));
  await page.keyboard.up('Space');
});

test('어느 화면에서도 걸이가 대화창, 알림과 겹치지 않고 환생 창이 화면 안에 든다', async ({ browser, server }) => {
  Object.assign(server.newcomer, {
    level: 30,
    hp: 40,
    boons: { slots: REBIRTH.max_slots },
    focus: { counts: WEAPONS.map(({ id }) => (id === KATANA ? 3 : 0)), band: 0 },
  });
  const sizes = [[960, 600], [1174, 700], [1175, 700], [845, 600], [700, 800], [360, 740]] as const;
  for (const [width, height] of sizes) {
    const [page, name] = [await open(browser, server, { viewport: { width, height } }), `폭${width}`];
    await start(page, name);
    // 전념 줄, 알림, 낮은 체력 줄이 모두 떠 있을 때를 본다.
    server.setMember(name, { level: 7, hp: 10, focus: { counts: WEAPONS.map(() => 3), band: bandOf(KATANA) } });
    for (let i = 0; i < 5; i++) server.give(name, COTTON_ROBE);
    for (let i = 0; i < 8; i++) server.actAs(name, { type: 'Chat', text: `${i}번째로 하는 조금 긴 인사입니다` });
    await expect(page.locator('.toasts > li')).not.toHaveCount(0);
    await page.keyboard.press('Digit9');
    await expect(page.locator('.deck-notes')).toContainText('빈 칸입니다');
    await expect(page.locator('.focus-line')).toBeVisible();
    await expect(rack(page)).toHaveCount(2 + REBIRTH.max_slots);

    const covered = await page.evaluate(() => {
      const box = (element: Element) => element.getBoundingClientRect();
      const own = box(document.querySelector('.weapon-rack')!);
      const others = [
        '.me', '.corner', '.chat', '.toasts > li', '.notice', '.low-hp-line', '.focus-line', '.skill-bar .slot',
      ];
      const inside = own.left >= 0 && own.right <= innerWidth && own.bottom <= innerHeight;
      return [
        ...(inside ? [] : ['화면 밖']),
        ...others.filter((name) =>
          [...document.querySelectorAll(name)].some((element) => {
            const { left, right, top, bottom, width: wide } = box(element);
            return wide > 0 && left < own.right && own.left < right && top < own.bottom && own.top < bottom;
          }),
        ),
      ];
    });
    expect(covered, `${width}×${height}`).toEqual([]);

    server.setMember(name, { level: 30 });
    await confirm(page, '스킬 재사용');
    for (const part of [dialog(page), stop(page), go(page)]) {
      await expect(part, `${width}×${height}`).toBeInViewport({ ratio: 1 });
    }
    await page.context().close();
  }
});

test('좁은 화면에서는 환생 창도 다른 창처럼 너비를 채우고 단추가 잘리지 않는다', async ({ browser, server }) => {
  server.newcomer.level = 30;
  for (const [width, wide] of [[320, 304], [360, 344], [640, 624], [641, 352]] as const) {
    const [page, name] = [await open(browser, server, { viewport: { width, height: 740 } }), `폭${width}`];
    await start(page, name);
    await confirm(page, '이동 속도');
    expect((await dialog(page).boundingBox())!.width, `${width}`).toBe(wide);
    for (const part of [dialog(page).getByRole('button', { name: '환생 닫기' }), stop(page), go(page)]) {
      await expect(part, `${width}`).toBeInViewport({ ratio: 1 });
    }
    await page.context().close();
  }
});

test('무기걸이가 있어도 전념 안내가 내 캐릭터를 통째로 가리지 않는다', async ({ browser, server }) => {
  Object.assign(server.newcomer, {
    level: 7,
    boons: { slots: 1 },
    focus: { counts: WEAPONS.map(() => 0), band: bandOf(KATANA, GLAIVE) },
  });
  for (const [width, height] of [[700, 700], [800, 600], [375, 553]] as const) {
    const [page, name] = [await open(browser, server, { viewport: { width, height } }), `높이${height}`];
    await start(page, name);
    server.give(name, arm(ORB), 0, Slot.Spare);
    await expect(rack(page).nth(1)).toHaveAccessibleName(/싸우면 전념이 끝남$/);
    await page.keyboard.press('Digit2');
    const advice = page.getByText(/^오브로 싸우면 이어 가던 전념/);
    await expect(advice).toBeVisible();
    // 캐릭터는 화면 가운데에서 위로 32px, 아래로 16px이다. 몸의 절반은 보여야 한다.
    const box = (await advice.boundingBox())!;
    const covered = Math.min(box.y + box.height, height / 2 + 16) - Math.max(box.y, height / 2 - 32);
    expect(covered, `${width}×${height}`).toBeLessThanOrEqual(26);
    await page.context().close();
  }
});

for (const width of [641, 700, 960]) {
  test(`${width}px: 여러 무기의 전념과 환생을 알리는 배너가 양옆의 칸을 가리지 않는다`, async ({ browser, server }) => {
    const earned = { counts: WEAPONS.map(({ id }) => (id === GLAIVE ? 0 : 1)), band: 0 };
    const cases = [
      [9, '염주 전념 1', (name: string) => server.setMember(name, { level: 10, focus: earned })],
      [30, '공격력 +10%', (name: string) => server.actAs(name, { type: 'Rebirth', boon: Boon.Power, weapon: KATANA })],
    ] as const;
    for (const [level, text, make] of cases) {
      Object.assign(server.newcomer, { level, boons: { slots: REBIRTH.max_slots } });
      const [page, name] = [await open(browser, server, { viewport: { width, height: 700 } }), `레벨${level}`];
      await start(page, name);
      make(name);
      await expect(page.locator('.banner')).toContainText(text);
      const covered = await page.evaluate(() => {
        const box = document.querySelector('.banner > div')!;
        const { left, right, top, bottom } = box.getBoundingClientRect();
        const others = ['.me', '.corner'].filter((part) => {
          const other = document.querySelector(part)!.getBoundingClientRect();
          return left < other.right && other.left < right && top < other.bottom && other.top < bottom;
        });
        return [...others, ...(box.scrollWidth > box.clientWidth ? ['넘침'] : [])];
      });
      expect(covered, text).toEqual([]);
    }
  });
}

/** 무기를 다시 바꿀 수 있을 때까지 기다린다. */
async function cooled(page: Page): Promise<void> {
  await expect.poll(() => page.evaluate((key) => window.__game!.cooldowns[key] ?? 0, CooldownKey.Swap)).toBe(0);
}
