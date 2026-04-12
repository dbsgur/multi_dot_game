import type { Skill } from './data';
import { DELTA } from './motion';

interface Spot {
  x: number;
  y: number;
}

/** 이동 스킬이 가는 쪽. 물러서는 스킬은 바라보는 쪽의 반대로 간다. */
export function strideDir({ shape }: Pick<Skill, 'shape'>, dir: number): number {
  return shape === 'backstep' ? dir ^ 1 : dir;
}

/**
 * `dir`을 보고 `from`에서 이동 스킬을 쓰면 설 자리. 걸을 수 없는 칸 앞에서 멈추고, 한 칸도 못 가면 null이다.
 * 서버의 `skill/stride.rs`와 같다.
 */
export function strideEnd(
  skill: Pick<Skill, 'shape' | 'size'>,
  from: Spot,
  dir: number,
  isWalkable: (x: number, y: number) => boolean,
): Spot | null {
  const [dx, dy] = DELTA[strideDir(skill, dir)]!;
  let steps = 0;
  while (steps < skill.size && isWalkable(from.x + dx * (steps + 1), from.y + dy * (steps + 1))) steps += 1;
  return steps === 0 ? null : { x: from.x + dx * steps, y: from.y + dy * steps };
}
