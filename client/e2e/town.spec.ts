import { type Locator, type Page, expect } from '@playwright/test';
import { type ClientMsg, Slot } from '../src/net/protocol';
import { pickZoom } from '../src/render/viewport';
import { open, start, test } from './support/mock-page';

const NAME = '나그네';
const SHOP = { x: 121, y: 118 };
const SMITH = { x: 135, y: 118 };
const [IRON_GLAIVE, BRONZE_KATANA, COTTON_ROBE, LEATHER_ARMOR, FIREFLY_RING] = [2, 9, 55, 57, 62];

const shop = (page: Page) => page.getByRole('dialog', { name: '상점' });
const smith = (page: Page) => page.getByRole('dialog', { name: '대장간' });
const sent = <T extends ClientMsg['type']>(server: { received: ClientMsg[] }, type: T) =>
  server.received.filter((msg) => msg.type === type);

test.describe('상점', () => {
  test('가까이서 F를 누르면 열리고, 물약을 여러 개 산다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    await page.keyboard.press('f');
    await expect(page.getByText('상점 주인이나 대장장이 가까이에서 누르세요.')).toBeVisible();

    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.setMember(NAME, { gold: 100 });
    await expect(page.getByRole('button', { name: 'F 상점 열기' })).toBeVisible();
    await page.keyboard.press('f');
    await shop(page).getByRole('button', { name: /^체력 물약/ }).click();
    await expect(shop(page)).toContainText('지금 5개');
    await shop(page).getByRole('button', { name: '하나 늘리기' }).click();
    await shop(page).getByRole('button', { name: '48골드에 사기' }).click();
    await expect(shop(page).getByText('체력 물약 6개를 샀습니다.')).toBeVisible();
    await expect(shop(page)).toContainText('지금 11개');

    // 남은 52골드로는 여섯 개까지다.
    await expect(shop(page).getByRole('button', { name: '살 수 있는 만큼 6개' })).toBeDisabled();
    await shop(page).getByRole('button', { name: '48골드에 사기' }).click();
    await expect(shop(page)).toContainText('4골드가 모자랍니다.');
    await expect(shop(page).getByRole('button', { name: /에 사기$/ })).toBeDisabled();
  });

  test('산 뒤에도 사기 단추가 그 자리에 있어 이어 누르면 계속 산다', async ({ browser, server }) => {
    const page = await open(browser, server, { viewport: { width: 1280, height: 720 } });
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.setMember(NAME, { gold: 500, hpPotion: 0 });
    await page.getByRole('button', { name: 'F 상점 열기' }).click();
    await shop(page).getByRole('button', { name: /^체력 물약/ }).click();
    const buy = shop(page).getByRole('button', { name: '40골드에 사기' });
    const { x, y, width, height } = (await buy.boundingBox())!;
    for (const count of [5, 10, 15]) {
      await page.mouse.click(x + width / 2, y + height / 2);
      await expect(shop(page)).toContainText(`지금 ${count}개`);
      expect((await buy.boundingBox())!.y).toBe(y);
    }
  });

  test('산 옷을 그 자리에서 입는다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.setMember(NAME, { gold: 35 });
    await page.getByRole('button', { name: 'F 상점 열기' }).click();
    await shop(page).getByRole('button', { name: /^무명옷/ }).click();
    await expect(shop(page)).toContainText('방어력3▲3');
    await shop(page).getByRole('button', { name: '30골드에 사기' }).click();
    await expect(shop(page).getByRole('status')).toHaveText('무명옷을 샀습니다.');
    await shop(page).getByRole('button', { name: '끼우기' }).click();
    await expect.poll(() => sent(server, 'Equip')).toHaveLength(1);
    // 입은 자리에서 못 산다는 말이 나오면 실패한 것처럼 보인다.
    await expect(shop(page)).toContainText('무명옷을 입었습니다.');
    await expect(shop(page)).not.toContainText('모자랍니다');
    await expect(shop(page).getByRole('button', { name: /^무명옷/ })).toContainText('입고 있음');
    await shop(page).getByRole('button', { name: /^무명옷/ }).click();
    await expect(shop(page)).toContainText('지금 낀 것과 같습니다.');
    await expect(shop(page)).toContainText('25골드가 모자랍니다.');
  });

  test('산 무기를 손에 들거나 예비 칸에 끼우면 어디에 끼웠는지 알린다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.setMember(NAME, { gold: 60 });
    await page.getByRole('button', { name: 'F 상점 열기' }).click();
    await shop(page).getByRole('button', { name: /^버들 활/ }).click();
    await expect(shop(page)).toContainText('무기 종류가 달라 바꿔 들면 체력과 공격력도 바뀝니다.');
    await shop(page).getByRole('button', { name: '30골드에 사기' }).click();
    await shop(page).getByRole('button', { name: '예비로 끼우기' }).click();
    await expect(shop(page)).toContainText('버들 활을 예비 칸에 끼웠습니다.');
    await expect(shop(page).getByRole('button', { name: /^버들 활/ })).toContainText('예비로 낌');
    await expect(shop(page).getByRole('button', { name: /^나무 카타나/ })).toContainText('들고 있음');

    await shop(page).getByRole('button', { name: /^유리 오브/ }).click();
    await shop(page).getByRole('button', { name: '30골드에 사기' }).click();
    await shop(page).getByRole('button', { name: '손에 들기' }).click();
    await expect(shop(page)).toContainText('유리 오브를 손에 들었습니다.');
    await expect(shop(page)).not.toContainText('모자랍니다');
  });

  test('옷과 지금 든 종류의 무기가 앞에 있고, 자판만으로 산다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME, '염주');
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.setMember(NAME, { gold: 100 });
    await expect(page.getByRole('button', { name: 'F 상점 열기' })).toBeVisible();
    await page.keyboard.press('f');
    await expect(shop(page).locator('.goods')).toContainText([
      '체력 물약', '마력 물약', '무명옷', '가죽 갑옷', '버들 염주', '박달 염주', '나무 언월도',
    ]);
    // 닫기, 사기, 팔기 다음이 물건이다.
    for (let i = 0; i < 4; i++) await page.keyboard.press('Tab');
    const potion = shop(page).getByRole('button', { name: /^체력 물약/ });
    await expect(potion).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(potion).toBeFocused();
    const buy = shop(page).getByRole('button', { name: '40골드에 사기' });
    for (let i = 0; i < 40 && !(await buy.evaluate((el) => el === document.activeElement)); i++) {
      await page.keyboard.press('Tab');
    }
    await page.keyboard.press('Space');
    await expect(shop(page).getByText('체력 물약 5개를 샀습니다.')).toBeVisible();
    await expect(shop(page)).toBeVisible();
    expect(sent(server, 'Attack')).toHaveLength(0);
    await page.keyboard.press('Escape');
    await expect(shop(page)).toBeHidden();
  });

  test('자판만으로 옷을 사서 입고, 판 뒤에도 초점이 창 안에 남는다', async ({ browser, server }) => {
    const page = await open(browser, server, { viewport: { width: 1280, height: 720 } });
    server.addMonster(1, SHOP.x, SHOP.y + 4);
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.setMember(NAME, { gold: 100 });
    for (const item of [IRON_GLAIVE, COTTON_ROBE]) server.give(NAME, item);
    await expect.poll(() => page.evaluate(() => window.__game!.bag.length)).toBe(3);
    await page.keyboard.press('f');
    const press = async (...keys: string[]) => {
      for (const key of keys) await page.keyboard.press(key);
    };
    const on = (name: string | RegExp) => shop(page).getByRole('button', { name });
    // 닫기, 사기, 팔기, 물약 묶음, 장비 묶음.
    await press('Tab', 'Tab', 'Tab', 'Tab', 'ArrowRight');
    await expect(on(/^마력 물약/)).toBeFocused();
    await press('Tab');
    await expect(on(/^무명옷/)).toBeFocused();
    await press('Enter', 'Tab');
    await expect(on('30골드에 사기')).toBeFocused();
    await press('Enter');
    await expect(on('끼우기')).toBeFocused();
    await press('Enter');
    await expect(shop(page)).toContainText('무명옷을 입었습니다.');
    await expect(page.getByLabel('대화 입력')).not.toBeFocused();
    await expect(shop(page)).toBeFocused();

    // 팔기에서 첫 칸을 골라 판다.
    await press('Tab', 'Tab', 'Tab', 'Enter', 'Tab', 'Enter', 'Tab');
    await expect(on('1개를 60골드에 팔기')).toBeFocused();
    // 옷을 입은 뒤 두 번 누름을 막는 잠금이 풀려야 팔린다.
    await expect(on('1개를 60골드에 팔기')).toBeEnabled();
    await press('Enter');
    await expect(shop(page).getByRole('status')).toHaveText('1개를 팔아 60골드를 받았습니다.');
    await expect(on(/^무명옷/)).toBeFocused();
    await press('Enter', 'Tab', 'Enter');
    await expect(shop(page)).toContainText('가방이 비어 있습니다.');
    await expect(shop(page)).toBeFocused();
    await press('Tab');
    await expect(on('상점 닫기')).toBeFocused();
    expect(await page.evaluate(() => window.__game!.target)).toBeNull();
  });

  test('자판으로 개수를 최대로 늘린 뒤에도 이어서 물약을 산다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.setMember(NAME, { gold: 100 });
    await page.getByRole('button', { name: 'F 상점 열기' }).click();
    await shop(page).getByRole('button', { name: /^체력 물약/ }).press('Enter');
    const most = shop(page).getByRole('button', { name: '살 수 있는 만큼 12개' });
    await most.press('Enter');
    await expect(most).toBeDisabled();
    await expect(most).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(shop(page).getByRole('button', { name: '96골드에 사기' })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(shop(page).getByRole('status').last()).toHaveText('체력 물약 12개를 샀습니다.');
    // 골드가 모자라 잠겨도 초점은 그 단추에 남아, 이어 누른 Enter가 대화창을 열지 않는다.
    const buy = shop(page).getByRole('button', { name: /에 사기$/ });
    await expect(buy).toBeDisabled();
    await page.keyboard.press('Enter');
    await expect(buy).toBeFocused();
    expect(sent(server, 'Buy')).toHaveLength(1);
  });

  test('마우스로 산 뒤의 Space는 공격이다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.setMember(NAME, { gold: 100 });
    await page.getByRole('button', { name: 'F 상점 열기' }).click();
    await shop(page).getByRole('button', { name: /^무명옷/ }).click();
    await shop(page).getByRole('button', { name: '30골드에 사기' }).click();
    await expect(shop(page).getByRole('button', { name: '끼우기' })).toBeVisible();
    await page.keyboard.press('Space');
    await expect(page.getByText('안전 구역에서는 공격할 수 없습니다.')).toBeVisible();
    expect(sent(server, 'Equip')).toHaveLength(0);
  });

  test('여러 개를 골라 팔고, 강화한 것과 희귀는 한 번 더 묻는다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.give(NAME, COTTON_ROBE, 0, Slot.Armor);
    for (let i = 0; i < 25; i++) server.give(NAME, COTTON_ROBE);
    server.give(NAME, IRON_GLAIVE, 3);
    server.give(NAME, FIREFLY_RING);
    await page.getByRole('button', { name: 'F 상점 열기' }).click();
    await shop(page).getByRole('button', { name: '팔기' }).click();
    await shop(page).getByRole('button', { name: '일반 등급 모두 고르기 (25)' }).click();
    await shop(page).getByRole('button', { name: '25개를 500골드에 팔기' }).click();
    await expect(shop(page).getByRole('status')).toHaveText('25개를 팔아 500골드를 받았습니다.');

    await shop(page).getByRole('button', { name: /^무쇠 언월도 \+3/ }).click();
    await shop(page).getByRole('button', { name: /^반딧불 반지/ }).click();
    const before = sent(server, 'Sell').length;
    await shop(page).getByRole('button', { name: '2개를 300골드에 팔기' }).click();
    await expect(shop(page)).toContainText('강화했거나 희귀한 장비가 있습니다. 팔면 되찾을 수 없습니다.');
    await expect(shop(page).getByRole('listitem')).toHaveText(['무쇠 언월도 +3', '반딧불 반지']);
    expect(sent(server, 'Sell')).toHaveLength(before);
    await shop(page).getByRole('button', { name: '그만두기' }).click();
    await shop(page).getByRole('button', { name: '2개를 300골드에 팔기' }).click();
    await shop(page).getByRole('button', { name: '2개 모두 팔기' }).click();
    await expect(shop(page)).toContainText('가방이 비어 있습니다.');
  });

  test('모두 고를 때 낀 것보다 좋은 장비는 빼고 알리며, 직접 고르면 판다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 2);
    server.give(NAME, COTTON_ROBE, 0, Slot.Armor);
    for (const item of [BRONZE_KATANA, COTTON_ROBE, LEATHER_ARMOR]) server.give(NAME, item);
    await page.getByRole('button', { name: 'F 상점 열기' }).click();
    await shop(page).getByRole('button', { name: '팔기' }).click();
    await expect(shop(page)).toContainText('낀 것보다 좋은 장비 2개는 뺐습니다. 팔려면 직접 고르세요.');
    await shop(page).getByRole('button', { name: '일반 등급 모두 고르기 (1)' }).click();
    await shop(page).getByRole('button', { name: '1개를 20골드에 팔기' }).click();
    await expect(shop(page).getByRole('button', { name: '일반 등급 모두 고르기 (0)' })).toBeDisabled();
    await shop(page).getByRole('button', { name: /^가죽 갑옷/ }).click();
    await shop(page).getByRole('button', { name: '1개를 150골드에 팔기' }).click();
    await expect(shop(page)).toContainText('낀 것보다 좋은 장비 1개는 뺐습니다.');
    expect(sent(server, 'Sell')).toHaveLength(2);
  });

  for (const [width, height] of [[1024, 640], [1280, 720]] as const) {
    test(`${width}x${height}: 장비 설명은 가방과 상점의 창을 가리지 않는다`, async ({ browser, server }) => {
      const page = await open(browser, server, { viewport: { width, height } });
      await start(page, NAME);
      server.warp(NAME, SHOP.x, SHOP.y + 2);
      server.give(NAME, COTTON_ROBE, 0, Slot.Armor);
      for (let i = 0; i < 27; i++) server.give(NAME, i % 2 ? LEATHER_ARMOR : BRONZE_KATANA);
      await expect.poll(() => page.evaluate(() => window.__game!.bag.length)).toBe(29);
      const tip = page.locator('.tooltip');
      const checkBeside = async (dialog: Locator) => {
        await expect(tip).toBeInViewport({ ratio: 1 });
        const [box, frame] = [await tip.boundingBox(), await dialog.boundingBox()];
        expect(box!.x + box!.width).toBeLessThanOrEqual(frame!.x);
      };
      const checkAll = async (dialog: Locator) => {
        for (const cell of await dialog.locator('.gear[data-uid]').all()) {
          await cell.hover();
          await checkBeside(dialog);
        }
        // 자판으로 골라도 같다.
        await page.mouse.move(5, height - 5);
        await expect(tip).toBeHidden();
        await dialog.locator('.gear-grid .gear').first().focus();
        await page.keyboard.press('ArrowDown');
        await checkBeside(dialog);
      };
      await page.keyboard.press('i');
      await checkAll(page.getByRole('dialog', { name: '가방' }));
      await page.keyboard.press('Escape');
      await page.getByRole('button', { name: 'F 상점 열기' }).click();
      await shop(page).getByRole('button', { name: '팔기' }).click();
      await checkAll(shop(page));
    });
  }

  test('상점 주인을 눌러 열고, 마을을 벗어나면 닫힌다', async ({ browser, server }) => {
    const page = await open(browser, server, { viewport: { width: 960, height: 640 } });
    await start(page, NAME);
    server.warp(NAME, SHOP.x, SHOP.y + 5);
    await page.waitForTimeout(500);
    // 내 캐릭터가 화면 가운데에 있고, 한 칸은 16픽셀이다.
    await page.mouse.click(480, 320 - 5 * 16 * pickZoom(960, 640));
    await expect(shop(page)).toBeVisible();
    server.warp(NAME, 160, 128);
    await expect(shop(page)).toBeHidden();
    await expect(page.getByText('안전 구역을 벗어나 창을 닫았습니다.')).toBeVisible();
  });
});

test.describe('대장간', () => {
  // 가짜 서버는 이 프로세스의 난수로 성패를 정한다.
  const { random } = Math;
  test.afterEach(() => {
    Math.random = random;
  });

  test('누르기 전에 숫자와 확률, 비용을 보이고 결과를 알린다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME, '오브');
    server.warp(NAME, SMITH.x, SMITH.y + 2);
    server.setMember(NAME, { gold: 100 });
    await expect(page.getByRole('button', { name: 'F 대장간 열기' })).toBeVisible();
    await page.keyboard.press('f');
    await expect(smith(page)).toContainText('유리 오브 → +1');
    await expect(smith(page)).toContainText(/공격력\d+ → \d+/);
    await expect(smith(page)).toContainText(/고양\d+\.\d% → \d+\.\d%/);
    await expect(smith(page)).toContainText('성공100%');

    await smith(page).getByRole('button', { name: '30골드로 강화하기' }).click();
    await expect(smith(page).getByRole('button', { name: '두드리는 중' })).toBeVisible();
    await expect(smith(page).getByText('강화에 성공했습니다. +1')).toBeVisible();
    await smith(page).getByRole('button', { name: '60골드로 강화하기' }).click();
    await expect(smith(page).getByText('강화에 성공했습니다. +2')).toBeVisible();
    await expect(smith(page)).toContainText('80골드가 모자랍니다.');
    await expect(smith(page).getByRole('button', { name: '90골드로 강화하기' })).toBeDisabled();
  });

  test('실패해도 장비는 그대로라고 알리고, 초점이 남아 이어서 누른다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    const uid = server.give(NAME, IRON_GLAIVE, 9, 1);
    server.warp(NAME, SMITH.x, SMITH.y + 2);
    server.setMember(NAME, { gold: 10_000 });
    await page.getByRole('button', { name: 'F 대장간 열기' }).click();
    await expect(smith(page)).toContainText('무쇠 언월도 +9 → +10');
    await expect(smith(page)).toContainText('실패하면 골드만 잃고 장비는 그대로입니다.');
    const strike = smith(page).getByRole('button', { name: '300골드로 강화하기' });
    await strike.focus();
    Math.random = () => 0.999;
    await page.keyboard.press('Enter');
    await expect(smith(page).getByText('강화에 실패했습니다. 장비는 그대로입니다.')).toBeVisible();
    await expect(strike).toBeFocused();
    Math.random = () => 0;
    await page.keyboard.press('Enter');
    // +10이 끝이 아니다. 같은 확률로 이어진다.
    await expect(smith(page)).toContainText('무쇠 언월도 +10 → +11');
    await expect(smith(page).getByRole('button', { name: '330골드로 강화하기' })).toBeEnabled();
    expect(sent(server, 'Enhance')).toEqual([
      { type: 'Enhance', uid },
      { type: 'Enhance', uid },
    ]);
  });

  test('+999까지 강화한 장비는 숫자가 넘치지 않고, 더 강화할 수 없다고 알린다', async ({ browser, server }) => {
    const page = await open(browser, server);
    await start(page, NAME);
    server.give(NAME, IRON_GLAIVE, 999, 1);
    server.warp(NAME, SMITH.x, SMITH.y + 2);
    server.setMember(NAME, { gold: 4_000_000_000 });
    await page.getByRole('button', { name: 'F 대장간 열기' }).click();
    await expect(smith(page)).toContainText('무쇠 언월도 +999');
    await expect(smith(page)).toContainText('더 강화할 수 없습니다.');
    await expect(smith(page).getByRole('button', { name: /강화하기/ })).toHaveCount(0);
    // 읽어 주는 글자만 담은 칸은 일부러 1px이다.
    const cut = await smith(page).evaluate((window) =>
      [...window.querySelectorAll('*:not(.sr-only)')]
        .filter((part) => part.clientWidth > 0 && part.scrollWidth > part.clientWidth + 1)
        .map((part) => part.textContent),
    );
    expect(cut).toEqual([]);
  });
});
