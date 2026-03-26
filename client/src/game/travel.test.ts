import { beforeEach, describe, expect, it } from 'vitest';
import { Weapon, receive, worldWith } from './testing';
import { NOT_IN_SAFE_ZONE_TEXT, NOT_VISITED_TEXT, firstVisited, hasVisited, whyNotTravel } from './travel';
import type { World } from './world';
import { HOME_TOWN, SAFE_ZONES, type Zone, centerOf } from './zones';

const [, EAST, WEST] = SAFE_ZONES as readonly Zone[] as readonly [Zone, Zone, Zone];
/** 초보자 마을과 동양의 안전지대. */
const TWO = 0b11;

it('가 본 안전지대는 표에 나오는 차례대로 비트 하나씩이다', () => {
  expect(HOME_TOWN).toBe(SAFE_ZONES[0]);
  expect(SAFE_ZONES.map((zone) => hasVisited(0b10011, zone))).toEqual([true, true, false, false, true]);
  expect(SAFE_ZONES.some((zone) => hasVisited(null, zone))).toBe(false);
});

it('접속해서 받은 것이 아니라 걸어서 새로 닿은 곳만 처음 간 곳이다', () => {
  expect(firstVisited(null, TWO)).toBeUndefined();
  expect(firstVisited(1, TWO)).toBe(EAST);
  expect(firstVisited(TWO, TWO)).toBeUndefined();
});

describe('바로 갈 수 없는 까닭', () => {
  let world: World;

  beforeEach(() => {
    world = worldWith(Weapon.Katana);
    receive(world, 0, { type: 'Visited', zones: TWO });
  });

  const standAt = ({ x, y }: { x: number; y: number }) => world.me.teleport(x, y);

  it('안전지대에서 가 본 다른 안전지대로는 갈 수 있다', () => {
    standAt(centerOf(HOME_TOWN));
    expect(whyNotTravel(world, EAST)).toBeNull();
    standAt(centerOf(EAST));
    expect(whyNotTravel(world, HOME_TOWN)).toBeNull();
  });

  it('지금 있는 곳, 안 가 본 곳, 안전지대 밖을 저마다 다르게 말한다', () => {
    standAt(centerOf(EAST));
    expect(whyNotTravel(world, EAST)).toBe('지금 있는 곳입니다.');
    expect(whyNotTravel(world, WEST)).toBe(NOT_VISITED_TEXT);
    standAt({ x: 200, y: 128 });
    expect(whyNotTravel(world, EAST)).toBe(NOT_IN_SAFE_ZONE_TEXT);
    expect(whyNotTravel(world, WEST)).toBe(NOT_VISITED_TEXT);
  });

  it('쓰러져 있으면 어디로도 갈 수 없다', () => {
    standAt(centerOf(HOME_TOWN));
    world.self!.dead = true;
    expect(whyNotTravel(world, EAST)).toContain('쓰러져');
  });
});
