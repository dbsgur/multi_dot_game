import weaponData from '@shared/data/weapons.json' with { type: 'json' };
import { FOCUS, type Skill, type SkillEffect, weaponOf } from './data';
import { powerPercent } from './rebirth';

/** 손에 든 무기의 공격력만큼 버프와 치유가 세지는 무기. */
const SUPPORT_WEAPONS: ReadonlySet<string> = new Set(['orb', 'beads']);
/** 줄이거나 막거나 키우는 비율은 아무리 세져도 이만큼까지다. */
const MAX_RATIO = 0.75;
const CAPPED: ReadonlySet<string> = new Set([
  'reduce', 'reflect', 'slow', 'haste', 'lifesteal', 'atk_up', 'atk_down', 'def_down', 'shield',
]);
/** 나머지는 서버가 백분율을 한 바이트로 알릴 수 있는 만큼까지다. */
const MOST_RATIO = 2.55;
const OVER_TIME: ReadonlySet<string> = new Set(['burn', 'bleed', 'poison']);

/** 스킬을 쓰는 사람. */
export interface Caster {
  /** 지금 적용되는 공격력. */
  atk: number;
  /** 이 스킬의 무기에 쌓인 전념. */
  focus: number;
  /** 손에 든 무기의 공격력(강화 포함). */
  weaponAtk: number;
  /** 이 스킬의 무기로 고른 공격력 은혜의 횟수. `atk`에는 이미 들어 있다. */
  boon: number;
}

// 셈은 모두 `docs/weapons.md`의 "세기"와 `crates/world`의 것과 같다.

export function isSupport(kind: number): boolean {
  return SUPPORT_WEAPONS.has(weaponOf(kind).key);
}

/** 한 번 때릴 때마다의 피해. 방어력은 빼지 않았다. */
export function blowOf({ power }: Skill, { atk, focus }: Caster): number {
  return floor(atk * (power * focusScale(focus)));
}

/** 효과의 세기. 0~1이고, 걸리기만 하는 것은 0이다. */
export function ratioOf({ weapon }: Skill, { kind, value }: SkillEffect, caster: Omit<Caster, 'atk'>): number {
  const { focus, weaponAtk, boon } = caster;
  const support = isSupport(weapon) ? (weaponData.support_per_atk * weaponAtk * powerPercent(boon)) / 100 : 0;
  const ratio = value * (focusScale(focus) + support);
  return Math.min(CAPPED.has(kind) ? MAX_RATIO : MOST_RATIO, ratio);
}

/** 지속 피해가 1초마다 깎는 체력. 지속 피해가 아니면 null. */
export function overTimeOf(skill: Skill, effect: SkillEffect, caster: Caster): number | null {
  if (!OVER_TIME.has(effect.kind)) return null;
  return Math.max(1, floor(caster.atk * ratioOf(skill, effect, caster)));
}

function focusScale(count: number): number {
  return 1 + FOCUS.power_per_band * count;
}

/** 내림. 딱 떨어져야 할 값이 소수 오차 때문에 1 작아지지 않게 한다. */
function floor(value: number): number {
  return Math.floor(value + 1e-6);
}
