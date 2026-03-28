import { MONSTERS, type MonsterKind } from './data';
import type { Stats } from './world';
import { ZONES, type Zone } from './zones';

/** 바깥 땅의 몬스터 앞에서 내가 얼마나 위험한지. */
export type Threat = 'safe' | 'risky' | 'deadly';

/** 이 이하로 맞고 쓰러지면 그만큼 위험하다. */
export const DEADLY_BLOWS = 4;
export const RISKY_BLOWS = 8;

/** 몬스터가 사는 땅에 권하는 환생 횟수. 가운데 땅이면 undefined. */
export function rebirthsFor({ zone }: MonsterKind): number | undefined {
  return zone === undefined ? undefined : ZONES[zone]!.rebirths;
}

/**
 * 머리 위에 적는 글. 바깥 땅의 몬스터는 모두 같은 레벨이라 레벨 대신 권하는 환생 횟수를 적는다.
 * `+`가 없으면 사람의 이름표에 적힌 환생 횟수처럼 읽힌다.
 */
export function foeTag(monster: MonsterKind): string {
  const rebirths = rebirthsFor(monster);
  return rebirths === undefined ? `Lv.${monster.level}` : `환생 ${rebirths}+`;
}

/** 기본 공격을 몇 번 맞으면 쓰러지는지. 셈은 `docs/game-rules.md`의 "전투"와 같다. */
export function blowsToFall({ atk, min_damage_ratio: least = 0 }: MonsterKind, { max_hp, def }: Stats): number {
  // 소수 오차로 1 커지지 않게 한다.
  const wound = Math.max(atk - def, Math.ceil(atk * least - 1e-6), 1);
  return Math.ceil(max_hp / wound);
}

/** 가운데 땅의 몬스터는 레벨로 알 수 있으므로 따지지 않는다. */
export function threatOf(monster: MonsterKind, stats: Stats | null): Threat {
  if (!stats || rebirthsFor(monster) === undefined) return 'safe';
  const blows = blowsToFall(monster, stats);
  if (blows <= DEADLY_BLOWS) return 'deadly';
  return blows <= RISKY_BLOWS ? 'risky' : 'safe';
}

/**
 * 구역의 어느 몬스터에게 맞아도 이만큼이면 쓰러진다.
 * 아주 위험하지 않은 몬스터가 하나라도 살면 undefined.
 */
export function fatalBlows({ id, rebirths }: Zone, stats: Stats): number | undefined {
  if (rebirths === undefined) return undefined;
  const natives = [...MONSTERS.values()].filter(({ zone }) => zone === id);
  if (natives.length === 0) return undefined;
  const most = Math.max(...natives.map((monster) => blowsToFall(monster, stats)));
  return most <= DEADLY_BLOWS ? most : undefined;
}
