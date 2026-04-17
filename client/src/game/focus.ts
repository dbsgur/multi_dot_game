import { FocusBand } from '../net/protocol';
import {
  FOCUS,
  MAX_LEVEL,
  SKILL_KEYS,
  type Skill,
  WEAPONS,
  isUltimate,
  isUnlocked,
  skillsOf,
  unlockOf,
  weaponOf,
} from './data';
import { josa } from './josa';

/** 서버가 알려 준 전념 상태. */
export interface Focus {
  /** 무기 번호 순서로 쌓인 전념의 수. */
  counts: readonly number[];
  /** 이번 구간에 싸운 무기들. 값은 `FocusBand`, 읽을 때는 `kindsIn`. */
  band: number;
  /** 한 구간에 함께 이어 갈 수 있는 무기의 수. 무기 칸 은혜마다 하나씩 는다. */
  most: number;
}

export const NO_FOCUS: Focus = { counts: [], band: FocusBand.None, most: 1 };

/** 이 번호의 칸까지는 스킬이 하나씩 열린다. 한 삶의 구간 수와 같다. */
const SKILL_STEPS = FOCUS.bands;
/** 이번 삶에는 열 수 없는 칸에 적는 말. */
export const NEXT_LIFE_TEXT = '환생해서 이어 쌓기';

/** 이 무기들로 싸운 구간의 `band`. */
export function bandOf(...kinds: number[]): number {
  return kinds.reduce<number>((band, kind) => band | (1 << (kind - 1)), FocusBand.None);
}

/** 이번 구간에 이어 가는 무기의 번호. 아직 안 싸웠거나 깨졌으면 비어 있다. */
export function kindsIn(band: number): number[] {
  if (band === FocusBand.Broken) return [];
  return WEAPONS.map(({ id }) => id).filter((kind) => (band & bandOf(kind)) !== 0);
}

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

/** 이 무기로 싸워도 이번 구간의 전념이 이어지는지. 이미 이어 가는 중이거나 자리가 남았다. */
function canJoin({ band, most }: Focus, kind: number): boolean {
  if (band === FocusBand.Broken) return false;
  const going = kindsIn(band);
  return going.includes(kind) || going.length < most;
}

/** 이번 삶의 남은 구간을 다 채워도 `slot`번째(1~6) 전념 칸에 닿을 수 없는지. */
export function isOutOfReach(focus: Focus, level: number, kind: number, slot: number): boolean {
  const open = bandAt(level) !== null && canJoin(focus, kind);
  return focusOf(focus, kind) + bandsLeft(level) + (open ? 1 : 0) < slot;
}

/** 이 무기의 잠긴 전념 칸 가운데 첫째 칸에 적을 말. 다 채웠거나 이번 삶에 닿을 수 없으면 null. */
export function focusState(
  focus: Focus,
  level: number,
  kind: number,
): { slot: number; text: string } | null {
  const slot = focusOf(focus, kind) + 1;
  if (slot > FOCUS.max || isOutOfReach(focus, level, kind, slot)) return null;
  const band = bandAt(level);
  if (!band) return { slot, text: `${FOCUS.first_level}레벨부터` };
  if (focus.band === FocusBand.Broken) return { slot, text: `이번엔 끝남, ${band.end}레벨부터 다시` };
  const { most } = focus;
  const going = kindsIn(focus.band);
  if (going.includes(kind)) {
    // 넷째와 다섯째는 열리는 스킬이 없다.
    const opens = slot <= SKILL_STEPS || slot === FOCUS.max;
    return { slot, text: `이어 가는 중, ${band.end}레벨에 ${opens ? '열림' : '쌓임'}` };
  }
  if (going.length === 0) return { slot, text: `처음 싸우는 ${most > 1 ? `${most}종류` : '무기'}로 정해집니다` };
  if (going.length < most) return { slot, text: `싸우면 함께 이어 감 (${going.length} / ${most}종류)` };
  return { slot, text: `이번엔 ${going.length < 3 ? namesOf(going) : `다른 ${going.length}종류`}로 이어 가는 중` };
}

/** 새 구간이 시작됐을 때 띄우는 말. 더 쌓을 무기가 하나도 없으면 null. */
export function bandStartText(focus: Focus, level: number, kind: number): string | null {
  const { name } = weaponOf(kind);
  const { most } = focus;
  const next = focusOf(focus, kind) + 1;
  if (next > FOCUS.max) {
    if (WEAPONS.every(({ id }) => focusOf(focus, id) >= FOCUS.max)) return null;
    return `${josa(name, '은', '는')} 전념을 다 채웠습니다. 다른 무기로 싸우면 그 무기에 전념이 쌓입니다`;
  }
  const fighting = `지금 든 무기: ${name}. 이제 ${most > 1 ? `${most}종류까지만` : '한 종류 무기로만'} 싸우면`;
  const goal = `${bandAt(level)!.end}레벨에`;
  if (next <= SKILL_STEPS) {
    return `${fighting} ${goal} ${most > 1 ? '싸운 무기마다 ' : ''}스킬이 두 개 열립니다`;
  }
  return next < FOCUS.max
    ? `${fighting} ${goal} ${name} 전념이 ${next}번이 되어 스킬이 모두 ${strengthOf(next)}% 강해집니다`
    : `${fighting} ${goal} ${name} ${ultimateText(kind)}가 열립니다`;
}

/** 이어 가던 것이 끝나면 다음 환생까지 얻을 수 없는 무기와 전념 칸. 잃을 것이 없는 무기는 뺀다. */
export function lossesOf(focus: Focus, level: number): { kind: number; slot: number }[] {
  // 이어 갔다면 닿을 수 있었던 칸이 꼭 하나다.
  return kindsIn(focus.band)
    .map((kind) => ({ kind, slot: focusOf(focus, kind) + bandsLeft(level) + 1 }))
    .filter(({ slot }) => slot <= FOCUS.max);
}

/** 이 무기로 싸우면 이어 가던 전념이 끝나 잃는 것이 있는지. */
export function wouldBreak(focus: Focus, level: number, kind: number): boolean {
  if (bandAt(level) === null || focus.band === FocusBand.Broken || canJoin(focus, kind)) return false;
  return lossesOf(focus, level).length > 0;
}

/** `slot`번째 전념으로 여는 스킬. 넷째와 다섯째는 여는 것이 없어 null. */
export function skillAt(kind: number, slot: number): { key: number; skill: Skill } | null {
  const skills = skillsOf(kind);
  const at = skills.findIndex((skill) => {
    const unlock = unlockOf(skill);
    return unlock.by === 'focus' && unlock.count === slot;
  });
  return at < 0 ? null : { key: at + 1, skill: skills[at]! };
}

/** 이어 가던 전념이 끝날 무기로 바꿨을 때 띄우는 말. */
export function breakText(focus: Focus, level: number, kind: number): string {
  const losses = lossesOf(focus, level);
  const [first] = losses;
  const losing = losses.length === 1 ? lossText(first!) : lossesText(losses);
  const text = `${weaponOf(kind).name}로 싸우면 ${losing}`;
  return isLastBand(level) ? text : `${text}. 새 전념은 ${bandAt(level)!.end}레벨부터 할 수 있습니다`;
}

function lossText({ kind, slot }: { kind: number; slot: number }): string {
  const ends = `${weaponOf(kind).name} 전념이 끝나고`;
  if (slot === FOCUS.max) return `${ends} ${ultimateText(kind)}는 환생하기 전에는 열 수 없습니다`;
  const lost = skillAt(kind, slot);
  return lost
    ? `${ends} ${SKILL_KEYS[lost.key - 1]} 스킬(${lost.skill.name})은 환생하기 전에는 열 수 없습니다`
    : `${ends} 환생하기 전에는 전념 ${slot}번째를 얻을 수 없습니다`;
}

function lossesText(losses: readonly { kind: number; slot: number }[]): string {
  const ends = `이어 가던 전념(${namesOf(losses.map(({ kind }) => kind))})이 모두 끝나고, 무기마다`;
  if (losses.every(({ slot }) => slot <= SKILL_STEPS)) return `${ends} 스킬 하나를 환생하기 전에는 열 수 없습니다`;
  if (losses.every(({ slot }) => slot === FOCUS.max)) return `${ends} 필살기를 환생하기 전에는 열 수 없습니다`;
  return `${ends} 전념 하나를 환생하기 전에는 얻을 수 없습니다`;
}

/** `kinds`로 이어 가던 전념이 싸워서 끝났을 때 띄우는 말. */
export function brokenText(level: number, kinds: readonly number[]): string {
  const free = isLastBand(level) ? '이제' : `${bandAt(level)!.end}레벨까지는`;
  const ended = kinds.length === 1 ? `${weaponOf(kinds[0]!).name} 전념이` : '이어 가던 전념이 모두';
  return `${ended} 끝났습니다. ${free} 어떤 무기로 싸워도 됩니다`;
}

/** 새로 쌓인 전념마다 무엇이 좋아졌는지 한 줄씩. 늘어난 것이 없으면 비어 있다. */
export function earnedLines(before: Focus, after: Focus): string[] {
  const grown = WEAPONS.map(({ id }) => id).filter((kind) => focusOf(after, kind) > focusOf(before, kind));
  if (grown.length === 0) return [];
  const opened = grown.filter((kind) => focusOf(after, kind) === FOCUS.max).map((kind) => {
    const { key, skill } = skillAt(kind, FOCUS.max)!;
    return `${skill.name}(${SKILL_KEYS[key - 1]})`;
  });
  const steps = grown.map((kind) => ({ name: weaponOf(kind).name, count: focusOf(after, kind) }));
  const [first] = steps;
  return [
    ...(opened.length > 0 ? [`필살기 ${opened.join(', ')}이 열렸습니다.`] : []),
    steps.length === 1
      ? `${first!.name} 전념 ${first!.count}: 이 무기의 스킬이 모두 ${strengthOf(first!.count)}% 강해졌습니다`
      : `${steps.map(({ name, count }) => `${name} 전념 ${count}(${strengthOf(count)}%)`).join(', ')}: 스킬이 모두 강해졌습니다`,
  ];
}

function namesOf(kinds: readonly number[]): string {
  return kinds.map((kind) => weaponOf(kind).name).join(', ');
}

/** "필살기(천하일섬)" */
function ultimateText(kind: number): string {
  return `필살기(${skillAt(kind, FOCUS.max)!.skill.name})`;
}

/** 전념 `count`번이 스킬에 더하는 세기의 백분율. */
export function strengthOf(count: number): number {
  return Math.round(count * FOCUS.power_per_band * 100);
}

function isLastBand(level: number): boolean {
  return bandAt(level)!.index === FOCUS.bands - 1;
}

/** 잠긴 필살기의 조건 아래에 적는 말. */
export function ultimateProgress(focus: Focus, kind: number): string {
  return `지금 ${focusOf(focus, kind)}번. 환생하며 이어 쌓습니다`;
}

/** 잠긴 스킬 칸에 적을 조건. 이미 열렸으면 null. */
export function lockText(skill: Skill, focus: Focus, level: number): string | null {
  if (isUnlocked(skill, level, focusOf(focus, skill.weapon))) return null;
  const unlock = unlockOf(skill);
  if (unlock.by === 'level') return `${unlock.level}레벨`;
  if (unlock.by !== 'focus') return null;
  // 필살기는 처음부터 여러 삶에 걸쳐 여는 것이라 이번 삶에 닿는지로 가르지 않는다.
  const isNextLife = !isUltimate(skill) && isOutOfReach(focus, level, skill.weapon, unlock.count);
  return isNextLife ? NEXT_LIFE_TEXT : `전념 ${unlock.count}번`;
}
