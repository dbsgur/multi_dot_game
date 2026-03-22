import { expect, test } from '@playwright/test';
import { WEAPONS } from '../src/game/data';
import { distance } from '../src/game/targeting';
import { isInTown } from '../src/game/zones';
import { join } from './support/player';
import { walk } from './support/walker';

/** 새 캐릭터가 혼자 잡을 수 있는 몬스터. */
const PREY = '먹물 토끼';
const EAST_GATE = { x: 155, y: 128 };

for (const { name: weapon, range } of WEAPONS.filter(({ key }) => ['katana', 'staff'].includes(key))) {
  test(`${weapon}를 고른 새 캐릭터가 마을을 나가 몬스터를 잡고 경험치를 얻는다`, async ({ browser }) => {
    test.setTimeout(120_000);
    const page = await join(browser, `사${Date.now().toString(36).slice(-5)}`, '', weapon);
    const guide = page.getByRole('region', { name: '도움말' });
    await expect(guide).toContainText('방향키나 W A S D');
    expect(await page.evaluate(() => window.__game!.stats)).toMatchObject({ level: 1, exp: 0 });

    await walk(page, async (at) => (isInTown(at.x, at.y) ? EAST_GATE : null));
    const howToFight = guide.filter({ hasText: 'Space를 누르고 있으면 공격' });
    await expect(howToFight).toBeVisible();

    const prey = async (at: { x: number; y: number }) => {
      const entities = await page.evaluate(() => window.__game!.entities);
      return entities
        .filter(({ name, hpPct }) => name === PREY && hpPct === 100)
        .sort((a, b) => distance(at, a) - distance(at, b))[0];
    };
    await walk(page, async (at) => {
      const found = (await prey(at)) ?? { x: 170, y: 128 };
      return distance(at, found) > range ? found : null;
    });
    await page.keyboard.down('Space');
    await expect
      .poll(() => page.evaluate(() => window.__game!.stats!.exp), { timeout: 30_000 })
      .toBeGreaterThan(0);
    await page.keyboard.up('Space');
    // 첫 몬스터가 장비를 떨어뜨리면 그 안내가 이어서 뜰 수 있다.
    await expect(howToFight).toBeHidden();
    expect((await page.evaluate(() => window.__game!.self!)).dead).toBe(false);
    await page.context().close();
  });
}
