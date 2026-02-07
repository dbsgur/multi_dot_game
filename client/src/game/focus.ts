import { FocusBand } from '../net/protocol';
import { FOCUS, MAX_LEVEL, type Skill, isUnlocked, unlockOf, weaponOf } from './data';

/** 서버가 알려 준 전념 상태. */
export interface Focus {
  /** 무기 번호 순서로 쌓인 전념의 수. */
  counts: readonly number[];
  /** 이번 구간에 싸운 무기의 번호, 없음, 깨짐. */
  band: number;
}

export const NO_FOCUS: Focus = { counts: [], band: FocusBand.None };

/** 전념을 세는 구간. 첫 구간만 5레벨부터 짧게 시작한다. */
interface Band {
  index: number;
  /** 이 레벨이 되면 끝난다. */
  end: number;
}

/** 5레벨 전이거나 30레벨이면 null. */
export function bandAt(level: number): Band | null {
  const { first_level, levels_per_band, bands } = FOCUS;
  if (level < first_level || level >= bands * levels_per_band) return null;
  const index = Math.floor(level / levels_per_band);
  return { index, end: (index + 1) * levels_per_band };
}

export function focusOf({ counts }: Focus, kind: number): number {
  return counts[kind - 1] ?? 0;
}

/** 아직 시작하지 않은 구간의 수. */
function bandsLeft(level: number): number {
  if (level >= MAX_LEVEL) return 0;
  const band = bandAt(level);
  return band ? FOCUS.bands - band.index - 1 : FOCUS.bands;
}

/** 남은 구간을 다 채워도 `slot`번째(1~3) 전념 칸을 열 수 없는지. */
export function isOutOfReach(focus: Focus, level: number, kind: number, slot: number): boolean {
  const open = bandAt(level) !== null && (focus.band === FocusBand.None || focus.band === kind);
  return focusOf(focus, kind) + bandsLeft(level) + (open ? 1 : 0) < slot;
}

/** 이 무기의 잠긴 전념 칸 가운데 첫째 칸에 적을 말. 다 열었거나 더 열 수 없으면 null. */
export function focusState(
  focus: Focus,
  level: number,
  kind: number,
): { slot: number; text: string } | null {
  const slot = focusOf(focus, kind) + 1;
  if (slot > FOCUS.bands || isOutOfReach(focus, level, kind, slot)) return null;
  const band = bandAt(level);
  if (!band) return { slot, text: `${FOCUS.first_level}레벨부터` };
  if (focus.band === FocusBand.None) return { slot, text: '처음 싸우는 무기로 정해집니다' };
  if (focus.band === FocusBand.Broken) return { slot, text: `이번엔 끝남, ${band.end}레벨부터 다시` };
  if (focus.band === kind) return { slot, text: `이어 가는 중, ${band.end}레벨에 열림` };
  return { slot, text: `이번엔 ${weaponOf(focus.band).name}로 이어 가는 중` };
}

/** 새 구간이 시작됐을 때 띄우는 말. */
export function bandStartText(level: number, kind: number): string {
  return `지금 든 무기: ${weaponOf(kind).name}. 이제 한 종류 무기로만 싸우면 ${bandAt(level)!.end}레벨에 스킬이 두 개 열립니다`;
}

/** 이 무기로 싸우면 이어 가던 전념이 끝나는지. */
export function wouldBreak(focus: Focus, level: number, kind: number): boolean {
  const { band } = focus;
  return bandAt(level) !== null && band !== FocusBand.None && band !== FocusBand.Broken && band !== kind;
}

/** 이어 가는 중에 다른 종류로 바꿨을 때 띄우는 말. */
export function breakText(focus: Focus, level: number, kind: number): string {
  const { index, end } = bandAt(level)!;
  const losing = `${weaponOf(kind).name}로 싸우면 ${weaponOf(focus.band).name} 전념이 끝납니다.`;
  const again = index + 1 < FOCUS.bands ? `열리고, ${end}레벨부터 다시 할 수 있습니다` : '열립니다';
  return `${losing} ${end}레벨에 스킬이 하나만 ${again}`;
}

/** 잠긴 스킬 칸에 적을 조건. 이미 열렸으면 null. */
export function lockText(skill: Skill, focus: Focus, level: number): string | null {
  if (isUnlocked(skill, level, focusOf(focus, skill.weapon))) return null;
  const unlock = unlockOf(skill);
  if (unlock.by === 'level') return `${unlock.level}레벨`;
  if (unlock.by !== 'focus') return null;
  return isOutOfReach(focus, level, skill.weapon, unlock.count) ? '열 수 없음' : `전념 ${unlock.count}번`;
}
