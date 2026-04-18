import { type Page, expect } from '@playwright/test';
import { BOSS, ITEMS, SKILL_KEYS, WEAPONS, aimsAhead, skillsOf } from '../src/game/data';
import { bandOf } from '../src/game/focus';
import { BossState, FocusBand, type ServerMsg, Slot } from '../src/net/protocol';
import type { FakeServer } from './support/fake-server';
import { open, start, test } from './support/mock-page';
import { entity, self } from './support/player';

const GOBLIN = 4;
const ORB = 8;
const BEADS = 9;
const KATANA = 2;
/** 동쪽 문 밖의 길. */
const FIELD = { x: 160, y: 128 };
const TOWN = { x: 128, y: 128 };
const waitingBoss: ServerMsg = {
  type: 'Boss', state: BossState.Waiting, next_in: 1500, id: 0, x: BOSS.x, y: BOSS.y, hp: 0, max_hp: 0,
};

const game = <K extends keyof NonNullable<Window['__game']>>(page: Page, key: K) =>
  page.evaluate((name) => window.__game![name], key);
const sent = (server: FakeServer, type: string) =>
  server.received.filter((msg) => msg.type === type);
const firstItem = (kind: number) => [...ITEMS.values()].find(({ weapon }) => weapon === kind)!;
const noFocus = () => WEAPONS.map(() => 0);

test.beforeEach(({ server }) => {
  Object.assign(server.spawn, FIELD);
});

for (const weapon of WEAPONS) {
  const { id, name, range } = weapon;
  test(`${name}: 스킬 여덟 개가 칸 순서의 키대로 나가고, 아홉째 필살기는 잠겨 있다`, async ({ browser, server }) => {
    server.newcomer.level = 30;
    server.newcomer.focus = { counts: WEAPONS.map(() => 3), band: FocusBand.None };
    const page = await open(browser, server);
    const errors: Error[] = [];
    page.on('pageerror', (error) => errors.push(error));
    // 바라보는 쪽으로 스킬을 쓰는 무기는 보고 서는 아래쪽에, 대상을 저절로 고르는 무기는 옆에 둔다.
    const away = Math.min(range, 3);
    const [dx, dy] = aimsAhead(weapon) ? [0, away] : [away, 0];
    const foe = server.addMonster(GOBLIN, FIELD.x + dx, FIELD.y + dy);
    server.foes.get(foe)!.hp = 1e6;
    await start(page, '나그네', name);
    const skills = skillsOf(id).slice(0, 8);
    const ultimate = skillsOf(id)[8]!;
    for (const [i, skill] of skills.entries()) {
      server.setMember('나그네', { hp: 200, mp: 100 });
      await page.keyboard.press(`Key${SKILL_KEYS[i]}`);
      await expect.poll(() => sent(server, 'Skill').length).toBe(i + 1);
      await expect(page.getByRole('button', { name: `${skill.name}, 마력` })).toHaveAccessibleName(
        /재사용 대기 중$/,
      );
    }
    await expect(page.getByRole('button', { name: new RegExp(`^${ultimate.name}, .*잠김`) })).toBeVisible();
    await page.keyboard.press('KeyG');
    await expect(page.getByText('아직 열리지 않은 스킬입니다.')).toBeVisible();
    expect(sent(server, 'Skill').map((msg) => msg.type === 'Skill' && msg.skill)).toEqual(
      skills.map((skill) => skill.id),
    );
    expect(errors).toEqual([]);
  });
}

test('숫자 키로 예비 무기를 들면 겉모습과 스킬 칸이 바뀌고 재사용 대기는 이어진다', async ({ browser, server }) => {
  const [mine, theirs] = [await open(browser, server), await open(browser, server)];
  // 카타나의 스킬은 바라보는 쪽으로 나간다. 접속하면 아래를 보고 선다.
  const foe = server.addMonster(GOBLIN, FIELD.x, FIELD.y + 1);
  server.afflict(foe, 'stun', 1, 60_000);
  await start(mine, '나그네');
  await start(theirs, '달빛', '활');
  await mine.keyboard.press('Digit2');
  await expect(mine.getByText('빈 칸입니다', { exact: false }).first()).toBeVisible();

  server.give('나그네', firstItem(ORB).id, 0, Slot.Spare);
  await expect(mine.getByRole('button', { name: `무기 바꾸기, 예비 ${firstItem(ORB).name}` })).toBeVisible();
  await mine.keyboard.press('KeyQ');
  await expect.poll(() => sent(server, 'Skill').length).toBe(1);
  await mine.keyboard.press('Digit2');
  await expect(mine.getByRole('button', { name: /^고양/ })).toBeVisible();
  await expect(mine.getByLabel('내 정보')).toContainText('오브 Lv.1');
  expect((await self(mine)).weapon).toBe(firstItem(ORB).id);
  await expect.poll(async () => (await entity(theirs, '나그네'))!.weapon).toBe(firstItem(ORB).id);

  await expect.poll(async () => (await game(mine, 'cooldowns'))[0] ?? 0).toBe(0);
  await mine.keyboard.press('Digit1');
  await expect(mine.getByRole('button', { name: /^발도/ })).toHaveAccessibleName(/재사용 대기 중$/);
});

test('무기를 바꿔 들고 바로 누른 스킬은 새 무기의 같은 칸으로 나간다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.give('나그네', firstItem(ORB).id, 0, Slot.Spare);
  await expect.poll(async () => (await game(page, 'bag')).length).toBe(2);
  await page.keyboard.press('Digit2');
  await page.keyboard.press('KeyQ');
  await expect.poll(() => sent(server, 'Skill')).toEqual([
    { type: 'Skill', skill: skillsOf(ORB)[0]!.id, target: 0 },
  ]);
  await expect(page.getByRole('button', { name: /^고양/ })).toHaveAccessibleName(/재사용 대기 중$/);
  await expect(page.getByText('아직 열리지 않은 스킬입니다.')).toHaveCount(0);
});

test('X와 C로 물약을 마시고 남은 수를 보여 준다', async ({ browser, server }) => {
  Object.assign(server.newcomer, { level: 10, mpPotion: 1 });
  const page = await open(browser, server);
  await start(page, '나그네');
  await page.keyboard.press('KeyX');
  await expect(page.getByText('이미 가득 차 있습니다.')).toBeVisible();
  server.setMember('나그네', { hp: 20, mp: 5 });
  // 거절 안내가 떠도 덮이지 않고, 체력이 찰 때까지 남아 있다.
  const warning = page.getByText(/체력이 낮습니다. ?X ?물약 5개/);
  await expect(warning).toBeVisible();
  await page.keyboard.press('KeyR');
  await expect(page.getByText('아직 열리지 않은 스킬입니다.')).toBeVisible();
  await expect(warning).toBeVisible();
  await page.waitForTimeout(2500);
  await expect(warning).toBeVisible();
  await page.keyboard.press('KeyX');
  await expect(page.getByText('체력이 낮습니다')).toBeHidden();
  await expect(page.getByRole('button', { name: /^체력 물약 4개/ })).toBeVisible();
  await page.keyboard.press('KeyC');
  await expect(page.getByRole('button', { name: /^마력 물약 0개/ })).toBeVisible();
  expect(sent(server, 'UsePotion')).toEqual([
    { type: 'UsePotion', kind: 0 }, { type: 'UsePotion', kind: 1 },
  ]);
});

test('체력 경고, 거절 안내, 전념 경고, 가입 권유, 첫 안내가 함께 떠도 서로 겹치지 않는다', async ({ browser, server }) => {
  Object.assign(server.newcomer, { level: 7, focus: { counts: noFocus(), band: bandOf(KATANA) } });
  for (const [width, height] of [[1024, 640], [1280, 720], [1280, 580]] as const) {
    const page = await open(browser, server, { viewport: { width, height } });
    const name = `폭${width}${height}`;
    await start(page, name);
    server.give(name, firstItem(ORB).id, 0, Slot.Spare);
    server.setMember(name, { hp: 12 });
    await expect.poll(async () => (await game(page, 'bag')).length).toBe(2);
    await expect(page.getByRole('button', { name: '가입하기' })).toBeVisible();
    // 이 둘은 0.2초마다 다시 그려서, 체력이 낮아진 뒤에도 잠깐은 보이지 않는다.
    for (const part of ['.guide', '.low-hp-line']) await expect(page.locator(part)).toBeVisible();
    await page.keyboard.press('Digit2');
    await expect(page.getByText(/^오브로 싸우면/)).toBeVisible();
    await page.keyboard.press('KeyR');
    const parts = [
      '.me', '.guide', '.corner', '.advice', '.low-hp-line', '.notice', '.focus-line span', '.slots.skills',
      '.toasts', '.chat',
    ];
    const boxes = await page.evaluate((names) => {
      // 내 캐릭터는 화면 가운데의 한 칸 남짓이다.
      const [x, y] = [innerWidth / 2, innerHeight / 2];
      const me = { name: '내 캐릭터', left: x - 16, right: x + 16, top: y - 32, bottom: y + 16 };
      return [me, ...names.map((name) => {
        const { left, right, top, bottom } = document.querySelector(name)!.getBoundingClientRect();
        return { name, left, right, top, bottom };
      })];
    }, parts);
    for (const { name: part, top, bottom } of boxes) expect(bottom, `${width} ${part}`).toBeGreaterThan(top);
    const overlaps = boxes.flatMap((a, i) =>
      boxes.slice(i + 1).flatMap((b) =>
        a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
          ? [`${width}: ${a.name} ${b.name}`]
          : [],
      ),
    );
    expect(overlaps).toEqual([]);
    await page.context().close();
  }
});

test('5레벨이 되면 누르던 공격을 멈추고 전념을 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const foe = server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  server.foes.get(foe)!.hp = 1e6;
  await start(page, '나그네', '염주');
  server.setMember('나그네', { level: 4 });
  await page.keyboard.down('Space');
  await expect.poll(() => sent(server, 'Attack').length).toBeGreaterThan(0);
  const marked = page.locator('.slot.next');
  await expect(marked).toHaveCount(0);

  server.setMember('나그네', { level: 5 });
  // 누르고 있던 것이 멈췄으므로 그 까닭도 적는다.
  await expect(
    page.getByText(
      /지금 든 무기: 염주\. 이제 한 종류 무기로만 싸우면 10레벨에 스킬이 두 개 열립니다\. 공격을 멈췄습니다/,
    ),
  ).toBeVisible();
  await expect(page.getByText('전념 1번: 처음 싸우는 무기로 정해집니다')).toBeVisible();
  await expect(marked).toHaveCount(1);
  const before = sent(server, 'Attack').length;
  await page.waitForTimeout(1500);
  expect(sent(server, 'Attack')).toHaveLength(before);

  await page.keyboard.up('Space');
  await page.keyboard.press('Space');
  await expect(page.getByText('전념 1번: 이어 가는 중, 10레벨에 열림')).toBeVisible();
  await expect(page.locator('.focus-line')).toHaveClass(/\bgoing\b/);
  expect((await game(page, 'focus')).band).toBe(bandOf(BEADS));
});

test('전념을 이어 가다 다른 무기를 들면 공격을 멈추고 미리 알린다', async ({ browser, server }) => {
  server.newcomer.level = 7;
  server.newcomer.focus = { counts: noFocus(), band: bandOf(KATANA) };
  const page = await open(browser, server);
  const foe = server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  server.foes.get(foe)!.hp = 1e6;
  server.afflict(foe, 'stun', 1, 60_000);
  await start(page, '나그네');
  server.give('나그네', firstItem(ORB).id, 0, Slot.Spare);
  await expect.poll(async () => (await game(page, 'bag')).length).toBe(2);
  await page.keyboard.down('Space');
  await expect.poll(() => sent(server, 'Attack').length).toBeGreaterThan(0);
  await page.keyboard.press('Digit2');
  const warning = page.getByText(/^오브로 싸우면 카타나 전념이 끝나고 F 스킬\(무념무상\)은 환생하기 전에는 열 수 없습니다/);
  await expect(warning).toBeVisible();
  await expect(page.getByText('전념 1번: 이번엔 카타나로 이어 가는 중')).toBeVisible();
  await page.waitForTimeout(1500);
  expect((await game(page, 'focus')).band).toBe(bandOf(KATANA));
  await page.keyboard.up('Space');

  // 싸우지 않고 되돌리면 경고가 바로 사라지고, 바꿔 싸우면 끝났다는 말로 바뀐다.
  await page.keyboard.press('Digit1');
  await expect(warning).toBeHidden({ timeout: 1000 });
  await expect.poll(async () => Object.keys(await game(page, 'cooldowns'))).toEqual([]);
  await page.keyboard.press('Digit2');
  await expect(warning).toBeVisible();
  await page.keyboard.press('Space');
  await expect(
    page.getByText('카타나 전념이 끝났습니다. 10레벨까지는 어떤 무기로 싸워도 됩니다'),
  ).toBeVisible();
  await expect(warning).toBeHidden();
  await expect.poll(async () => Object.keys(await game(page, 'cooldowns'))).toEqual([]);
  await page.keyboard.press('Digit1');
  // 경고한 대로 F 칸은 이번 삶에 열 수 없게 된다.
  await expect(page.getByRole('button', { name: /^무념무상.*환생해서 이어 쌓기$/ })).toBeVisible();
});

test('열린 스킬의 카드에 지금 내 값을 적고, 전념이 쌓이면 얼마나 강해졌는지 알린다', async ({ browser, server }) => {
  Object.assign(server.newcomer, { level: 9, exp: 1619, focus: { counts: noFocus(), band: bandOf(KATANA) } });
  const page = await open(browser, server);
  const foe = server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  server.foes.get(foe)!.hp = 1;
  await start(page, '나그네');
  const [draw, , , parry] = skillsOf(KATANA);
  const card = page.locator('.skill-card');
  const blow = async (scale: number) =>
    `지금 피해 ${Math.floor((await game(page, 'stats'))!.atk * draw!.power * scale)} (방어력을 빼기 전)`;
  await page.getByRole('button', { name: new RegExp(`^${draw!.name}`) }).hover();
  await expect(card).toContainText(await blow(1));
  await page.getByRole('button', { name: new RegExp(`^${parry!.name}`) }).hover();
  await expect(card).not.toContainText('지금');

  await page.keyboard.press('Space');
  await expect(page.getByText('카타나 전념 1: 이 무기의 스킬이 모두 15% 강해졌습니다')).toBeVisible();
  await expect(card).toContainText('지금 받는 피해 감소 57.5%');
  await page.getByRole('button', { name: new RegExp(`^${draw!.name}`) }).hover();
  await expect(card).toContainText(await blow(1.15));
});

test('사람을 눌러 치유하고, 때릴 몬스터는 그대로 둔다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const foe = server.addMonster(GOBLIN, FIELD.x + 2, FIELD.y);
  const friend = server.addPlayer('달빛', KATANA, FIELD.x - 3, FIELD.y, { level: 10 });
  server.members.get(friend)!.hp = 30;
  await start(page, '나그네', '염주');
  // 구역 이름이 뜨면 첫 화면을 그린 것이다.
  await expect(page.getByLabel('지도').first()).toContainText('초급 사냥터');
  await page.keyboard.press('Tab');
  // 화면 가운데가 내 칸이고, 이 창에서는 한 칸이 32픽셀이다.
  await page.mouse.click(480 - 3 * 32, 320 - 8);
  expect([await game(page, 'target'), await game(page, 'ally')]).toEqual([foe, friend]);
  await expect(page.getByLabel('치유할 사람')).toContainText('달빛');

  await page.keyboard.press('KeyQ');
  const [touch] = skillsOf(BEADS);
  await expect.poll(() => sent(server, 'Skill')).toEqual([
    { type: 'Skill', skill: touch!.id, target: friend },
  ]);
  await expect.poll(async () => (await entity(page, '달빛'))!.hpPct).toBeGreaterThan(30);
  await page.keyboard.press('Escape');
  expect([await game(page, 'target'), await game(page, 'ally')]).toEqual([null, null]);
});

test('걸린 효과를 남은 시간과 건 사람의 이름으로 보여 준다', async ({ browser, server }) => {
  const page = await open(browser, server);
  const foe = server.addMonster(GOBLIN, FIELD.x + 1, FIELD.y);
  const friend = server.addPlayer('달빛', ORB, FIELD.x - 1, FIELD.y);
  await start(page, '나그네');
  await expect.poll(() => entity(page, '달빛')).not.toBeNull();
  server.afflict(server.idOf('나그네'), 'atk_up', 0.2, 5000, friend);
  server.afflict(foe, 'stun', 1, 3000, friend);
  const mine = page.getByLabel('내 정보').getByRole('listitem');
  await expect(mine).toContainText(['공격력 증가 20%, 달빛']);
  expect((await self(page)).statuses).toEqual(['atk_up']);
  expect((await entity(page, '덤불 멧돼지'))!.statuses).toEqual(['stun']);
  await page.keyboard.press('Tab');
  await expect(page.getByLabel('대상', { exact: true }).getByRole('listitem')).toContainText(['기절']);
  await expect(mine).toHaveCount(0, { timeout: 7000 });
});

test('보스가 나오거나 떠날 때까지의 시간과 방향을 늘 보이고, 나타나면 알린다', async ({ browser, server }) => {
  const page = await open(browser, server);
  await start(page, '나그네');
  server.waitForBoss(125);
  const map = page.getByLabel('지도').first();
  await expect(map).toContainText(/2:0\d 뒤 등장/);
  await expect(map).toContainText('남동쪽 108칸');
  await expect(page.getByLabel('보스')).toBeHidden();

  server.summonBoss(64);
  await expect(page.getByText(`${BOSS.name} 등장`)).toBeVisible();
  await expect(map).toContainText(/1:0\d 뒤 떠남/);
  await expect(map).toContainText(/0:5\d 뒤 떠남/, { timeout: 8000 });
  // 멀리 있는 사람의 화면은 막대로 가리지 않는다.
  await expect(page.getByLabel('보스')).toBeHidden();
});

test('보스 곁에서는 체력 막대와 점수를 보이고, 쓰러지면 다시 기다린다', async ({ browser, server }) => {
  Object.assign(server.spawn, { x: BOSS.x - 4, y: BOSS.y });
  server.newcomer.level = 30;
  const page = await open(browser, server);
  await start(page, '나그네', '지팡이');
  const boss = server.summonBoss();
  const panel = page.getByLabel('보스');
  await expect(panel).toContainText('점수 0/6');
  server.broadcast({ type: 'BossPoints', points: 3, need: 6 });
  await expect(panel).toContainText('점수 3/6');
  await page.keyboard.press('Space');
  await expect.poll(async () => (await game(page, 'boss'))!.hp).toBeLessThan(BOSS.hp_base);
  // 보스는 큰 막대가 따로 있으므로 대상 칸을 겹쳐 띄우지 않는다.
  expect(await game(page, 'target')).toBe(boss);
  await expect(page.getByLabel('대상', { exact: true })).toBeHidden();

  server.foes.get(boss)!.hp = 1;
  await page.keyboard.down('Space');
  await expect(panel).toBeHidden();
  await page.keyboard.up('Space');
  await expect(page.getByLabel('지도').first()).toContainText('뒤 등장');
});

for (const [width, height] of [[1024, 640], [1280, 720]] as const) {
  test(`${width}x${height}: 보스와 싸우다 쓰러지면 모여서 돌아가라고 깨어난 뒤까지 알린다`, async ({ browser, server }) => {
    const page = await open(browser, server, { viewport: { width, height } });
    await start(page, '나그네');
    const advice = page.getByText('90초 안에 돌아가면 이어서 싸울 수 있습니다. 여럿이면 마을에서 모여 함께 가세요');
    const panel = page.getByLabel('쓰러짐').locator('.panel');
    const id = server.idOf('나그네');
    const fall = async (...msgs: ServerMsg[]) => {
      server.send('나그네', ...msgs, { type: 'Death', id });
      await expect(panel).toBeVisible();
    };
    const revive = async () => {
      server.warp('나그네', TOWN.x, TOWN.y);
      await expect(panel).toBeHidden();
    };
    // 보스가 없거나, 있어도 아직 점수가 없을 때.
    await fall();
    await revive();
    const boss = server.summonBoss();
    await fall({ type: 'BossPoints', points: 0, need: 6 });
    await revive();
    await expect(advice).toHaveCount(0);

    await fall({ type: 'BossPoints', points: 1, need: 6 });
    await expect(advice).toBeVisible();
    const shownAt = Date.now();
    const boxes = [await advice.boundingBox(), await panel.boundingBox(), await page.locator('.skill-bar').boundingBox()];
    const [line, death, skills] = boxes.map((box) => box!);
    expect(line!.y).toBeGreaterThanOrEqual(death!.y + death!.height);
    expect(line!.y + line!.height).toBeLessThanOrEqual(skills!.y);
    await revive();
    await page.waitForTimeout(6000 - (Date.now() - shownAt));
    await expect(advice).toBeVisible();
    await expect(advice).toHaveCount(0, { timeout: 4000 });

    // 보스와 함께 쓰러졌으면 돌아갈 까닭이 없다.
    server.endBoss(boss, '나그네', { type: 'Death', id: boss }, waitingBoss, { type: 'Death', id });
    await expect(panel).toBeVisible();
    await expect(advice).toHaveCount(0);
  });
}

test('어느 너비에서도 싸우는 칸들이 서로 겹치거나 화면을 넘지 않는다', async ({ browser, server }) => {
  server.newcomer.level = 30;
  for (const width of [360, 390, 700, 844, 845, 960, 1174, 1175, 1280, 1920]) {
    const page = await open(browser, server, { viewport: { width, height: width < 700 ? 844 : 720 } });
    await start(page, `폭${width}`, '오브');
    const boxes = await page.evaluate(() =>
      ['.me', '.corner', '.skill-bar', '.chat'].map((name) => {
        const { left, right, top, bottom } = document.querySelector(name)!.getBoundingClientRect();
        return { name, left, right, top, bottom };
      }),
    );
    for (const box of boxes) {
      expect(box.left, `${width} ${box.name}`).toBeGreaterThanOrEqual(0);
      expect(box.right, `${width} ${box.name}`).toBeLessThanOrEqual(width);
    }
    const overlaps = boxes.flatMap((a, i) =>
      boxes.slice(i + 1).flatMap((b) =>
        a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
          ? [`${width}: ${a.name} ${b.name}`]
          : [],
      ),
    );
    expect(overlaps).toEqual([]);
    const slots = await page.locator('.skill-bar .slot').evaluateAll((all) =>
      all.map((slot) => {
        const { left, right, top, bottom } = slot.getBoundingClientRect();
        return { left, right, top, bottom };
      }),
    );
    expect(slots).toHaveLength(14);
    const [bar] = boxes.filter(({ name }) => name === '.skill-bar');
    for (const [i, a] of slots.entries()) {
      expect(a.left, `${width} ${i}번째 칸`).toBeGreaterThanOrEqual(bar!.left);
      expect(a.right, `${width} ${i}번째 칸`).toBeLessThanOrEqual(bar!.right);
      const covered = slots.slice(i + 1).filter(
        (b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom,
      );
      expect(covered, `${width} ${i}번째 칸`).toEqual([]);
    }
    await page.context().close();
  }
});
