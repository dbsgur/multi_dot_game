import type { World } from '../game/world';
import type { ClientMsg } from '../net/protocol';
import type { Sheet } from '../render/sheet';
import type { GearLock } from './gear-lock';
import type { Tooltip } from './tooltip';

/** 창들이 함께 쓰는 것. */
export interface MenuContext {
  readonly sheet: Sheet;
  readonly world: World;
  readonly tooltip: Tooltip;
  readonly lock: GearLock;
  /** 보내지 못했으면 false. */
  send(msg: ClientMsg): boolean;
}

export const OFFLINE_TEXT = '연결이 끊겨 보내지 못했습니다.';
