import type { Game } from './game';
import type { Stats } from './game/world';

export interface DebugEntity {
  id: number;
  name: string;
  kind: 'player' | 'monster';
  /** 서버가 마지막으로 알려 준 칸. */
  x: number;
  y: number;
  /** 지금 화면에 그려지는 위치. */
  shownX: number;
  shownY: number;
  hpPct: number;
  dead: boolean;
}

export interface GameDebug {
  readonly self: {
    id: number;
    name: string;
    x: number;
    y: number;
    dir: number;
    dead: boolean;
  } | null;
  readonly stats: Stats | null;
  /** 고른 몬스터의 번호. */
  readonly target: number | null;
  readonly entities: DebugEntity[];
  readonly transport: string | null;
  readonly rtt: number | null;
  readonly fps: number;
}

declare global {
  interface Window {
    __game?: GameDebug;
  }
}

/** 개발 서버이거나 주소에 `?debug`가 있을 때만 붙인다. */
export function exposeDebug(current: () => Game | null): void {
  let frames: number[] = [];
  const count = (now: number) => {
    frames.push(now);
    frames = frames.filter((at) => now - at < 1000);
    requestAnimationFrame(count);
  };
  requestAnimationFrame(count);

  window.__game = {
    get self() {
      const world = current()?.world;
      if (!world?.self) return null;
      const { self, me } = world;
      return { id: self.id, name: self.name, x: me.x, y: me.y, dir: me.dir, dead: self.dead };
    },
    get stats() {
      return current()?.world.stats ?? null;
    },
    get target() {
      return current()?.combat.target?.id ?? null;
    },
    get entities() {
      const now = performance.now();
      return [...(current()?.world.entities.values() ?? [])].map((entity) => {
        const { id, name, kind, hpPct, dead, motion } = entity;
        const { x: shownX, y: shownY } = motion.sample(now);
        return { id, name, kind, x: motion.x, y: motion.y, shownX, shownY, hpPct, dead };
      });
    },
    get transport() {
      return current()?.connection.kind ?? null;
    },
    get rtt() {
      return current()?.connection.rtt ?? null;
    },
    get fps() {
      return frames.length;
    },
  };
}
