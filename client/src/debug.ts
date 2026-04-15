import type { Game } from './game';
import { type Focus, NO_FOCUS } from './game/focus';
import { type Boons, NO_BOONS, tagText } from './game/rebirth';
import { describeStatus } from './game/status';
import type { Character, ItemStack, Stats } from './game/world';

export interface DebugEntity {
  id: number;
  name: string;
  /** 사람이면 머리 위에 적힌 이름. 몬스터는 빈 글자. */
  tag: string;
  level: number;
  kind: 'player' | 'monster';
  /** 서버가 마지막으로 알려 준 칸. */
  x: number;
  y: number;
  /** 지금 화면에 그려지는 위치. */
  shownX: number;
  shownY: number;
  hpPct: number;
  dead: boolean;
  /** 손에 든 무기의 item id. 몬스터는 0. */
  weapon: number;
  /** 걸려 있는 효과의 이름. */
  statuses: string[];
}

export interface GameDebug {
  readonly self: {
    id: number;
    name: string;
    tag: string;
    x: number;
    y: number;
    /** 지금 화면에 그려지는 위치. */
    shownX: number;
    shownY: number;
    dir: number;
    dead: boolean;
    weapon: number;
    statuses: string[];
  } | null;
  readonly stats: Stats | null;
  /** 가진 장비 전부. 낀 것도 들어 있다. */
  readonly bag: readonly ItemStack[];
  readonly focus: Focus;
  readonly boons: Boons;
  /** 재사용 대기가 끝나지 않은 것과 남은 시간. 열쇠는 스킬 id나 `CooldownKey`. */
  readonly cooldowns: Record<number, number>;
  /** 보스가 없으면 `id`는 0이다. `changesIn`은 나타나거나 떠날 때까지 남은 시간. */
  readonly boss: {
    id: number;
    x: number;
    y: number;
    hp: number;
    maxHp: number;
    changesIn: number;
    points: number;
  } | null;
  /** 고른 몬스터의 번호. */
  readonly target: number | null;
  /** 치유하려고 고른 사람의 번호. */
  readonly ally: number | null;
  /** 떠 있거나 곧 뜰 숫자와 글자. */
  readonly numbers: string[];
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
      const { id, name, dead, weapon } = self;
      const { x, y, dir } = me;
      const { x: shownX, y: shownY } = me.pose(performance.now());
      return {
        id, name, tag: tagText(self), x, y, shownX, shownY, dir, dead, weapon, statuses: statusesOf(self),
      };
    },
    get stats() {
      return current()?.world.stats ?? null;
    },
    get bag() {
      return current()?.world.inventory ?? [];
    },
    get focus() {
      return current()?.world.focus ?? NO_FOCUS;
    },
    get boons() {
      return current()?.world.boons ?? NO_BOONS;
    },
    get cooldowns() {
      const now = performance.now();
      const all = [...(current()?.world.cooldowns ?? [])].map(([key, { start, ms }]) => [
        key,
        start + ms - now,
      ]);
      return Object.fromEntries(all.filter(([, left]) => left! > 0));
    },
    get boss() {
      const world = current()?.world;
      if (!world?.boss) return null;
      const { changesAt, ...boss } = world.boss;
      const changesIn = Math.max(0, changesAt - performance.now());
      return { ...boss, changesIn, points: world.bossPoints?.points ?? 0 };
    },
    get target() {
      return current()?.combat.target?.id ?? null;
    },
    get ally() {
      return current()?.combat.ally?.id ?? null;
    },
    get numbers() {
      return current()?.world.effects.texts.map(({ text }) => text) ?? [];
    },
    get entities() {
      const now = performance.now();
      return [...(current()?.world.entities.values() ?? [])].map((entity) => {
        const { id, name, kind, hpPct, dead, motion } = entity;
        const level = entity.kind === 'monster' ? entity.race.level : entity.level;
        const { x: shownX, y: shownY } = motion.sample(now);
        return {
          id, name, level, kind, x: motion.x, y: motion.y, shownX, shownY, hpPct, dead,
          tag: entity.kind === 'player' ? tagText(entity) : '',
          weapon: entity.kind === 'player' ? entity.weapon : 0,
          statuses: statusesOf(entity),
        };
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

function statusesOf({ statuses }: Character): string[] {
  return statuses.active(performance.now()).map(({ kind }) => describeStatus(kind)!.key);
}
