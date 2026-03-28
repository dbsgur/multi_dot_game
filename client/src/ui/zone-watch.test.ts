import { beforeEach, expect, it } from 'vitest';
import { Weapon, boons, receive, stats, worldWith } from '../game/testing';
import type { World } from '../game/world';
import { ZONES, centerOf } from '../game/zones';
import { ZoneWatch } from './zone-watch';

/** 어느 땅에서나 몇 대는 버티는 사람. */
const sturdy = stats({ level: 30, max_hp: 1_000_000 });
let world: World;
let watch: ZoneWatch;
let shown: string[][];
let now: number;

beforeEach(() => {
  world = worldWith(Weapon.Katana, sturdy);
  shown = [];
  watch = new ZoneWatch({ show: (...news) => void shown.push(news) });
  now = 100_000;
});

const rebirthsOf = (key: string) => ZONES.find((zone) => zone.key === key)!.rebirths!;
const reborn = (count: number) => receive(world, now, boons({ speed: count }));
/** 그 칸으로 갔을 때 뜬 띠. 뜨지 않았으면 undefined. */
function at(x: number, y: number, after = 30_000): string[] | undefined {
  now += after;
  world.me.teleport(x, y);
  watch.update(world, now);
  return shown.splice(0)[0];
}

it('가운데 땅은 이름과 알맞은 레벨을 알리고, 레벨이 낮으면 위험하다고 한다', () => {
  expect(at(160, 128)).toEqual(['zone', '초급 사냥터', '1~10레벨']);
  receive(world, now, stats({ level: 1 }));
  expect(at(200, 128)).toEqual(['danger', '중급 사냥터', '11~20레벨', '지금 레벨 1에는 위험합니다.']);
  expect(at(128, 128)).toEqual(['zone', '초보자 마을', '안전 구역']);
});

it('큰 땅이 바뀌면 땅 이름도 함께 알리고, 안전지대에 들렀다 나와도 같은 땅이다', () => {
  reborn(1000);
  expect(at(270, 0)).toEqual(['zone', '동양 · 대숲', `환생 ${rebirthsOf('east_1')}번부터`]);
  expect(at(320, 0)).toEqual(['zone', '옛 절터', `환생 ${rebirthsOf('east_2')}번부터`]);
  expect(at(336, 119)).toEqual(['zone', '동양 나루터', '안전 구역']);
  expect(at(360, 0)?.[1]).toBe('사신의 산');
  expect(at(128, -20)?.[1]).toBe('천국 · 구름 들판');
  expect(at(128, 20)?.[1]).toBe('고급 사냥터');
  expect(at(270, 0)?.[1]).toBe('동양 · 대숲');
});

it('바깥 땅은 레벨이 아니라 환생 횟수로 위험을 따진다', () => {
  expect(at(270, 0)).toEqual([
    'danger', '동양 · 대숲', `환생 ${rebirthsOf('east_1')}번부터 권합니다. 지금은 0번입니다.`,
  ]);
  reborn(rebirthsOf('east_1'));
  receive(world, now, { ...sturdy, level: 1 });
  expect(at(128, 128)?.[0]).toBe('zone');
  expect(at(270, 0)?.[0]).toBe('zone');
});

it('환생을 많이 했어도 맨몸이라 몇 대 못 버티면 몇 대인지 알린다', () => {
  reborn(1000);
  receive(world, now, stats({ level: 1, max_hp: 72, def: 0 }));
  expect(at(270, 0)).toEqual([
    'danger', '동양 · 대숲', `환생 ${rebirthsOf('east_1')}번부터`, '몬스터에게 한 대만 맞아도 쓰러집니다.',
  ]);
  receive(world, now, stats({ level: 1, max_hp: 200, def: 0 }));
  expect(at(128, 128)?.[0]).toBe('zone');
  expect(at(270, 0)?.[3]).toBe('몬스터에게 3대만 맞아도 쓰러집니다.');
});

it('20초 안에 되돌아오면 다시 뜨지 않는다', () => {
  expect(at(160, 128)).toBeDefined();
  expect(at(200, 128, 1000)).toBeDefined();
  expect(at(160, 128, 1000)).toBeUndefined();
  expect(at(200, 128, 30_000)).toBeDefined();
});

it('바로 이동해 왔으면 방금 본 이름이라도 다시 알린다', () => {
  expect(at(128, 128)).toBeDefined();
  expect(at(336, 119, 1000)).toBeDefined();
  watch.forget();
  expect(at(128, 128, 1000)?.[1]).toBe('초보자 마을');
});

it('어느 안전지대에서나 안전 구역이라고 알린다', () => {
  for (const zone of ZONES.filter(({ safe }) => safe)) {
    const { x, y } = centerOf(zone);
    expect(at(x, y)).toEqual(['zone', zone.name, '안전 구역']);
  }
});
