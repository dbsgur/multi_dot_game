import { expect, test } from '@playwright/test';
import { WEAPONS, isMove, skillsOf } from '../src/game/data';
import { strideEnd } from '../src/game/stride';
import { distance } from '../src/game/targeting';
import { isInTown } from '../src/game/zones';
import { join, self } from './support/player';
import { map, walk } from './support/walker';

/** 새 캐릭터가 혼자 잡을 수 있는 몬스터. */
const PREY = '먹물 토끼';
const EAST_GATE = { x: 155, y: 128 };

for (const { name: weapon, range } of WEAPONS.filter(({ key }) => ['katana', 'staff'].includes(key))) {
  test(`${weapon}를 고른 새 캐릭터가 마을을 나가 몬스터를 잡고 경험치를 얻는다`, async ({ browser }) => {
    test.setTimeout(120_000);
    const page = await join(browser, `사${Date.now().toString(36).slice(-5)}`, '', weapon);
    const guide = page.getByRole('region', { name: '도움말' });
    await expect(guide).toContainText('방향키를 누르고 있으면');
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

test('Z를 누르면 이동 스킬로 옮겨 가고, 이어서 걸어도 자리가 어긋나지 않는다', async ({ browser }) => {
  const staff = WEAPONS.find(({ key }) => key === 'staff')!;
  const skill = skillsOf(staff.id).find(isMove)!;
  const page = await join(browser, `이${Date.now().toString(36).slice(-5)}`, '', staff.name);
  const from = await self(page);
  const to = strideEnd(skill, from, from.dir, (x, y) => map.isWalkable(x, y))!;
  expect(distance(from, to)).toBe(skill.size);

  // 마을 안에서도 나간다.
  expect(isInTown(from.x, from.y)).toBe(true);
  await page.keyboard.press('KeyZ');
  await expect.poll(() => self(page)).toMatchObject({ ...to, dir: from.dir });
  await expect.poll(async () => (await self(page)).shownY).toBe(to.y);
  const left = await page.evaluate((id) => window.__game!.cooldowns[id], skill.id);
  expect(left).toBeGreaterThan(skill.cooldown_ms - 2000);

  // 옮겨 간 자리에서 서버와 어긋나지 않고 이어 걷는다. 어긋났으면 걸음이 거절되어 되돌아온다.
  await page.keyboard.down('ArrowRight');
  await expect.poll(async () => (await self(page)).x).toBeGreaterThan(to.x + 1);
  await page.keyboard.up('ArrowRight');
  await page.waitForTimeout(600);
  const stopped = await self(page);
  expect(stopped).toMatchObject({ y: to.y });
  expect(stopped.x).toBeGreaterThan(to.x + 1);
  await page.waitForTimeout(400);
  expect(await self(page)).toMatchObject({ x: stopped.x, y: stopped.y });

  // 재사용을 기다리는 동안에는 다시 나가지 않는다.
  await page.keyboard.press('KeyZ');
  await expect(page.getByText('아직 쓸 수 없습니다.')).toBeVisible();
  expect(await self(page)).toMatchObject({ x: stopped.x, y: stopped.y });
  await page.context().close();
});
