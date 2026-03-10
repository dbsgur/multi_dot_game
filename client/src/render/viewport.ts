import type { Pose } from '../game/motion';

export const TILE_PX = 16;
/** 서버가 보여 주기로 보장하는 범위. */
export const MAX_TILES_X = 64;
export const MAX_TILES_Y = 32;
/** 짧은 변에 이 정도 칸이 보이게 한다. */
const COMFORT_TILES_X = 18;
const COMFORT_TILES_Y = 20;

/** 그림 1픽셀을 화면의 실제 픽셀 몇 개로 그릴지. 정수여야 픽셀이 고르다. */
export function pickZoom(width: number, height: number): number {
  const fill = Math.max(width / (MAX_TILES_X * TILE_PX), height / (MAX_TILES_Y * TILE_PX));
  const comfort = Math.min(
    width / (COMFORT_TILES_X * TILE_PX),
    height / (COMFORT_TILES_Y * TILE_PX),
  );
  return Math.max(1, Math.ceil(fill), Math.floor(comfort));
}

/** 칸 좌표를 화면의 실제 픽셀로 바꾼다. 모든 값을 정수로 맞춰 움직일 때 떨리지 않게 한다. */
export class Camera {
  zoom = 1;
  /** 월드 원점의 화면 위치. */
  originX = 0;
  originY = 0;
  private width = 0;
  private height = 0;

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
    this.zoom = pickZoom(width, height);
  }

  /** `shake`는 흔들린 만큼. 그림 픽셀이다. */
  follow({ x, y }: Pick<Pose, 'x' | 'y'>, shake = { x: 0, y: 0 }): void {
    this.originX = (this.width >> 1) - this.footX(x) + shake.x * this.zoom;
    this.originY = (this.height >> 1) - this.footY(y) + (TILE_PX / 2 + shake.y) * this.zoom;
  }

  /** 가운데에서 가장자리까지의 칸 수. */
  get half(): { x: number; y: number } {
    const size = TILE_PX * this.zoom * 2;
    return { x: this.width / size, y: this.height / size };
  }

  /** 칸 아래 가운데. 캐릭터 그림의 기준점이 놓이는 곳이다. */
  footX(x: number): number {
    return Math.round((x + 0.5) * TILE_PX * this.zoom);
  }

  footY(y: number): number {
    return Math.round((y + 1) * TILE_PX * this.zoom);
  }

  /** 화면에 걸치는 칸 범위(양 끝 포함). */
  visibleTiles(): { left: number; top: number; right: number; bottom: number } {
    const size = TILE_PX * this.zoom;
    return {
      left: Math.floor(-this.originX / size),
      top: Math.floor(-this.originY / size),
      right: Math.floor((this.width - 1 - this.originX) / size),
      bottom: Math.floor((this.height - 1 - this.originY) / size),
    };
  }
}
