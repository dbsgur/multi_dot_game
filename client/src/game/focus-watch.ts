import { FocusBand, Slot } from '../net/protocol';
import { kindOf } from './data';
import { bandAt, bandStartText, breakText, brokenText, kindsIn, wouldBreak } from './focus';
import type { Self, World } from './world';

/** `start`와 `break`는 싸움을 멈추고 알릴 말, `broken`은 알리기만 할 말, `clear`는 알린 말을 거둘 때. */
export type FocusNews = { type: 'start' | 'break' | 'broken'; text: string } | { type: 'clear' };

/** 지난번에 본 것. */
interface Seen {
  self: Self;
  level: number;
  kind: number;
  band: number;
  /** 손에 든 무기로 싸우면 이어 가던 전념이 끝나는지. */
  risky: boolean;
}

/** 실수로 전념이 정해지거나 깨지지 않게, 싸움을 멈추고 알려야 할 때를 찾는다. */
export class FocusWatch {
  private seen: Seen | null = null;

  /** 서버의 프레임을 받을 때마다 부른다. 새로 할 일이 없으면 null. */
  update({ self, stats, focus }: World): FocusNews | null {
    if (!self || !stats || self.weapon === 0) return null;
    const { level } = stats;
    const { band } = focus;
    const before = this.seen;
    const kind = kindOf(self.weapon);
    const risky = wouldBreak(focus, level, kind);
    this.seen = { self, level, kind, band, risky };
    // 막 접속한 것은 바뀐 것이 아니다.
    if (before?.self !== self) return null;
    const now = bandAt(level);
    if (now && now.index !== bandAt(before.level)?.index) {
      return { type: 'start', text: bandStartText(level, kind) };
    }
    const [ended] = kindsIn(before.band);
    if (band === FocusBand.Broken && ended !== undefined) {
      return { type: 'broken', text: brokenText(level, ended) };
    }
    if (risky && kind !== before.kind) return { type: 'break', text: breakText(focus, level, kind) };
    return before.risky && !risky ? { type: 'clear' } : null;
  }

  /** 예비 무기로 바꾸면 할 말. 서버의 답이 오는 사이에 누르고 있던 공격이 나가지 않게 미리 묻는다. */
  beforeSwap(world: World): FocusNews | null {
    const spare = world.worn(Slot.Spare);
    if (!spare || !world.stats) return null;
    const { focus, stats } = world;
    const kind = kindOf(spare.item);
    if (!wouldBreak(focus, stats.level, kind)) return null;
    return { type: 'break', text: breakText(focus, stats.level, kind) };
  }
}
