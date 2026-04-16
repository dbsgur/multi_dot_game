import type { Texture } from 'pixi.js';
import type { Traced } from './body-outline';

/** 검은 오라의 안쪽을 따라 도는 빛의 두께. */
export const RIM_REACH = 2;
/** 빛이 번지는 거리들. 강화의 오라가 쓰는 것만 만든다. */
export const REACHES = [RIM_REACH, 3, 4, 5, 6] as const;

/** 번지는 빛 한 장과, 발에서 잰 그 왼쪽 위의 자리. */
export interface Spread {
  readonly texture: Texture;
  readonly x: number;
  readonly y: number;
}

/** 사람 그림 한 장에서 무기가 보이는 자리. `FigureSet.edge`가 떠낸다. */
export interface WeaponEdge {
  readonly line: Traced;
  /** 둘레의 선이 지나는 칸들. 발에서 잰다. */
  readonly spots: readonly (readonly [number, number])[];
  /** 번지는 거리마다의 빛. */
  readonly spreads: ReadonlyMap<number, Spread>;
}
