import { describe, expect, it } from 'vitest';
import { ITEMS, WEAPONS } from '../game/data';
import { DEFAULT_LOOK, randomLook } from '../game/look';
import { starterGear } from '../game/worn';
import { Dir } from '../net/protocol';
import { BODY, POSES, attackPose, drawFigure, figureKey, toRgba, walkPose, whiten } from './figure';

describe('그 자리에서 그리는 사람 그림', () => {
  it('무기마다 서 있기와 걷기 둘, 공격이 방향마다 있다', () => {
    expect(POSES).toHaveLength(12);
    for (const { id, key } of WEAPONS) {
      const pictures = drawFigure(DEFAULT_LOOK, starterGear(id));
      for (const pose of POSES) expect(pictures.get(pose).data.length, `${key} ${pose}`).toBeGreaterThan(0);
      // 같은 자세를 다시 찾으면 풀어 둔 것을 준다.
      expect(pictures.get('down/0')).toBe(pictures.get('down/0'));
    }
  });

  /** 모든 무기와 갑옷, 장신구가 적어도 한 번씩 나오는 차림들. 남는 자리에는 가장 좋은 것을 낀다. */
  const byIndex = (slot: string) => [...ITEMS.values()].filter((item) => item.slot === slot).map(({ id }) => id);
  const [weapons, armors, accessories] = [byIndex('weapon'), byIndex('armor'), byIndex('accessory')];
  const outfits = weapons.map((weapon, i) => ({
    weapon,
    armor: armors[i] ?? armors.at(-1)!,
    accessory: accessories[i] ?? accessories.at(-1)!,
  }));

  it('무엇을 끼든 그림 안에 몸이 통째로 들어 있고, 발의 자리는 픽셀에 맞는다', () => {
    const looks = [DEFAULT_LOOK, randomLook(() => 0.9999)];
    for (const worn of [...WEAPONS.map(({ id }) => starterGear(id)), ...outfits]) {
      const pictures = drawFigure(looks[worn.weapon % 2]!, worn);
      for (const pose of POSES) {
        const { w, h, anchorX, anchorY, data, edge } = pictures.get(pose);
        const name = `${figureKey(0, worn)} ${pose}`;
        const [footX, footY] = [anchorX * w, anchorY * h];
        // 폭이 홀수면 발이 반 칸에 놓인다.
        expect(footX * 2, name).toBeCloseTo(Math.round(footX * 2), 6);
        expect(footY, name).toBeCloseTo(Math.round(footY), 6);
        // 발에서 위로 몸의 높이, 좌우로 몸의 폭의 절반이 그림 안이다.
        expect(footY, name).toBeGreaterThanOrEqual(BODY.h);
        expect(footY, name).toBeLessThanOrEqual(h);
        expect(footX, name).toBeGreaterThanOrEqual(BODY.w / 2);
        expect(w - footX, name).toBeGreaterThanOrEqual(BODY.w / 2);
        // 화면의 한 칸(16)을 크게 벗어나 이웃을 가리지 않는다.
        expect(w, name).toBeLessThanOrEqual(pose.startsWith('attack/') ? 48 : 32);
        expect(h, name).toBeLessThanOrEqual(32);
        expect([data.length, edge.length], name).toEqual([w * h * 4, w * h * 4]);
        expect(data.some((value, at) => at % 4 === 3 && value > 0), name).toBe(true);
      }
    }
  });

  it('같은 모습이 같은 것을 끼면 다시 그리지 않고, 하나라도 다르면 다른 그림이다', () => {
    const worn = starterGear(WEAPONS[0]!.id);
    expect(drawFigure(DEFAULT_LOOK, worn)).toBe(drawFigure(DEFAULT_LOOK, { ...worn }));
    const keys = [
      figureKey(3, worn), figureKey(2, worn), figureKey(3, starterGear(2)),
      figureKey(3, { ...worn, armor: armors[0]! }), figureKey(3, { ...worn, accessory: accessories[0]! }),
    ];
    expect(new Set(keys).size).toBe(keys.length);
  });

  it('무기가 아닌 것을 들었다고 와도 그린다. 가방을 받기 전의 0도 그렇다', () => {
    const first = starterGear(1);
    for (const weapon of [0, armors[0]!, 255]) {
      const odd = { weapon, armor: weapons[0]!, accessory: 255 };
      expect(figureKey(7, odd)).toBe(figureKey(7, first));
      expect(drawFigure(7, odd)).toBe(drawFigure(7, first));
    }
  });

  it('보는 쪽과 걸음으로 자세를 고른다. 오른쪽은 왼쪽 그림을 뒤집어 쓴다', () => {
    expect(walkPose(Dir.Down, 0)).toBe('down/0');
    expect(walkPose(Dir.Up, 2)).toBe('up/2');
    expect(walkPose(Dir.Left, 1)).toBe('side/1');
    expect(walkPose(Dir.Right, 1)).toBe('side/1');
    expect(attackPose(Dir.Right)).toBe('attack/side');
    expect(attackPose(Dir.Up)).toBe('attack/up');
  });

  it('팔레트 번호 0은 비우고, 하얀 그림은 모양과 비침을 그대로 둔다', () => {
    const data = toRgba({ width: 2, height: 1, pixels: Uint8Array.of(0, 1) });
    expect([...data.slice(0, 4)]).toEqual([0, 0, 0, 0]);
    expect(data[7]).toBe(255);
    const lit = whiten(Uint8ClampedArray.of(1, 2, 3, 0, 4, 5, 6, 80, 7, 8, 9, 255));
    expect([...lit]).toEqual([0, 0, 0, 0, 0xfb, 0xf5, 0xe3, 80, 0xfb, 0xf5, 0xe3, 255]);
  });
});
