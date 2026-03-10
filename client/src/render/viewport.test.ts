import { describe, expect, it } from 'vitest';
import { SCREEN } from '../game/targeting';
import { Camera, MAX_TILES_X, MAX_TILES_Y, TILE_PX, pickZoom } from './viewport';

const SCREENS = [
  [360, 640], [1080, 1920], [1366, 768], [1920, 1080], [2880, 1800], [3440, 1440], [5120, 1440],
  [3840, 2160], [200, 3000],
] as const;

describe('화면 배율', () => {
  it.each(SCREENS)('%i×%i에서 보장 범위를 넘게 보여 주지 않는다', (width, height) => {
    const zoom = pickZoom(width, height);
    expect(Number.isInteger(zoom)).toBe(true);
    expect(width / zoom / TILE_PX).toBeLessThanOrEqual(MAX_TILES_X);
    expect(height / zoom / TILE_PX).toBeLessThanOrEqual(MAX_TILES_Y);
  });

  it('흔한 화면에서 적당한 크기로 보인다', () => {
    expect(pickZoom(1920, 1080)).toBe(3);
    expect(pickZoom(1366, 768)).toBe(2);
    expect(pickZoom(1080, 1920)).toBe(4);
  });
});

describe('Camera', () => {
  it('따라가는 대상이 화면 가운데에서 움직이지 않는다', () => {
    const camera = new Camera();
    camera.resize(1365, 767);
    for (let x = 100; x < 101; x += 0.013) {
      camera.follow({ x, y: 50 + x / 7 });
      expect(camera.originX + camera.footX(x)).toBe(682);
      expect(camera.originY + camera.footY(50 + x / 7)).toBe(383 + 8 * camera.zoom);
    }
  });

  it('흔들리는 동안에는 그만큼만 옮겨 그리고, 픽셀에 맞춘다', () => {
    const camera = new Camera();
    camera.resize(960, 640);
    camera.follow({ x: 10, y: 10 });
    const { originX, originY, zoom } = camera;
    camera.follow({ x: 10, y: 10 }, { x: 3, y: -2 });
    expect([camera.originX - originX, camera.originY - originY]).toEqual([3 * zoom, -2 * zoom]);
  });

  it.each(SCREENS)('%i×%i의 절반은 화면 전체 스킬이 닿는 범위를 넘지 않는다', (width, height) => {
    const camera = new Camera();
    camera.resize(width, height);
    // 보이는 몬스터는 모두 맞아야 한다.
    expect(camera.half.x).toBeLessThanOrEqual(SCREEN.x);
    expect(camera.half.y).toBeLessThanOrEqual(SCREEN.y);
  });

  it('화면에 걸치는 칸을 빠짐없이 센다', () => {
    const camera = new Camera();
    camera.resize(640, 640);
    camera.follow({ x: 10, y: 10 });
    const size = TILE_PX * camera.zoom;
    const { left, right, top, bottom } = camera.visibleTiles();
    expect(camera.originX + left * size).toBeLessThanOrEqual(0);
    expect(camera.originX + (right + 1) * size).toBeGreaterThanOrEqual(640);
    expect(camera.originY + top * size).toBeLessThanOrEqual(0);
    expect(camera.originY + (bottom + 1) * size).toBeGreaterThanOrEqual(640);
  });
});
