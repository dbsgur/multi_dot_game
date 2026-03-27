import { describe, expect, it } from 'vitest';
import { SAFE_ZONES, SIGNS, ZONES, type Zone, centerOf, homeOf, isDangerous, signText, zoneAt, zoneDetail } from './zones';

const zoneOf = (key: string): Zone => ZONES.find((zone) => zone.key === key)!;
const OUTER = ZONES.filter(({ rebirths }) => rebirths !== undefined);

it.each([
  [104, 151, 'town'], [103, 128, 'beginner'], [152, 128, 'beginner'], [73, 182, 'beginner'],
  [72, 128, 'middle'], [36, 219, 'middle'], [35, 128, 'advanced'], [228, 236, 'advanced'],
  [0, 0, 'advanced'], [256, 120, 'east_1'], [336, 119, 'east_town'], [-1, 120, 'west_1'],
  [128, -1, 'heaven'], [128, -144, 'paradise'], [128, 256, 'hell_west'], [128, 399, 'hell_east'],
  [-214, 0, 'space_1'], [469, 469, 'space_1'], [-448, -352, 'space_3'], [703, 607, 'space_3'],
])('(%i, %i)은 %s', (x, y, key) => {
  expect(zoneAt(x, y)?.key).toBe(key);
});

it('맵 밖에는 구역이 없다', () => {
  expect(zoneAt(704, 0)).toBeUndefined();
  expect(zoneAt(0, -353)).toBeUndefined();
});

describe('위험한 구역', () => {
  const dangers = (level: number, rebirths: number) =>
    ZONES.filter((zone) => isDangerous(zone, level, rebirths)).map(({ key }) => key);

  it('가운데 땅은 구역의 몬스터보다 레벨이 한참 낮으면 위험하다', () => {
    const center = (level: number) => dangers(level, Infinity);
    expect(center(1)).toEqual(['middle', 'advanced']);
    expect(center(8)).toEqual(['advanced']);
    expect(center(18)).toEqual([]);
  });

  it('바깥 땅은 레벨과 상관없이 환생 횟수가 모자라면 위험하다', () => {
    expect(dangers(30, 0)).toEqual(OUTER.map(({ key }) => key));
    for (const zone of OUTER) {
      expect(isDangerous(zone, 1, zone.rebirths!)).toBe(false);
      expect(isDangerous(zone, 30, zone.rebirths! - 1)).toBe(true);
    }
  });
});

it.each([
  [20, 20, 'town'], [300, 20, 'east_town'], [-120, 390, 'west_town'], [10, -10, 'heaven_town'],
  // 우주에서는 가장 가까운 곳이다.
  [690, 120, 'east_town'], [-300, 130, 'west_town'], [120, -340, 'heaven_town'], [120, 600, 'hell_town'],
])('(%i, %i)에서 쓰러지면 %s에서 깨어난다', (x, y, key) => {
  expect(homeOf(x, y).key).toBe(key);
});

describe('글', () => {
  it('정해 둔 글이 없으면 권하는 환생 횟수를 적는다', () => {
    expect(zoneDetail(zoneOf('beginner'))).toBe('1~10레벨');
    expect(zoneDetail(zoneOf('east_1'))).toBe(`환생 ${zoneOf('east_1').rebirths}번부터`);
  });

  it('팻말은 사냥터면 땅 이름과 환생 횟수를, 안전지대면 이름을 가리킨다', () => {
    const sign = { x: 0, y: 0 };
    expect(signText({ ...sign, zone: zoneOf('east_1').id, arrow: '→' })).toBe(
      `→ 동양 · 환생 ${zoneOf('east_1').rebirths}번부터`,
    );
    expect(signText({ ...sign, zone: zoneOf('town').id, arrow: '←' })).toBe('← 초보자 마을');
  });

  it('문은 여덟이고, 문마다 바깥과 안전지대를 가리키는 팻말이 하나씩 있다', () => {
    const [outward, homeward] = [SIGNS.filter(({ zone }) => !ZONES[zone]!.safe), SIGNS.filter(({ zone }) => ZONES[zone]!.safe)];
    expect([outward.length, homeward.length]).toEqual([8, 8]);
  });
});

it('안전지대는 다섯이고, 0보다 작은 자리에서도 한가운데는 서버와 같은 칸이다', () => {
  expect(SAFE_ZONES.map((zone) => [zone.name, centerOf(zone)])).toEqual([
    ['초보자 마을', { x: 128, y: 128 }],
    ['동양 나루터', { x: 336, y: 119 }],
    ['서양 성채', { x: -80, y: 119 }],
    ['하늘 신전', { x: 123, y: -68 }],
    ['검은 사당', { x: 135, y: 320 }],
  ]);
});
