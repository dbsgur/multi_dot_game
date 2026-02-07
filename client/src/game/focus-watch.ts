import { Slot } from '../net/protocol';
import { kindOf } from './data';
import { bandAt, bandStartText, breakText, wouldBreak } from './focus';
import type { Self, World } from './world';

/** 실수로 전념이 정해지거나 깨지지 않게, 싸움을 멈추고 알려야 할 때를 찾는다. */
export class FocusWatch {
  private seen: { self: Self; level: number; kind: number } | null = null;

  /** 서버의 프레임을 받을 때마다 부른다. 알릴 말이 없으면 null. */
  update({ self, stats, focus }: World): string | null {
    if (!self || !stats || self.weapon === 0) return null;
    const { level } = stats;
    const before = this.seen;
    const kind = kindOf(self.weapon);
    this.seen = { self, level, kind };
    // 막 접속한 것은 바뀐 것이 아니다.
    if (before?.self !== self) return null;
    const band = bandAt(level);
    if (band && band.index !== bandAt(before.level)?.index) return bandStartText(level, kind);
    if (kind !== before.kind && wouldBreak(focus, level, kind)) return breakText(focus, level, kind);
    return null;
  }

  /** 예비 무기로 바꾸면 할 말. 서버의 답이 오는 사이에 누르고 있던 공격이 나가지 않게 미리 묻는다. */
  beforeSwap(world: World): string | null {
    const spare = world.worn(Slot.Spare);
    if (!spare || !world.stats) return null;
    const { focus, stats } = world;
    const kind = kindOf(spare.item);
    return wouldBreak(focus, stats.level, kind) ? breakText(focus, stats.level, kind) : null;
  }
}
