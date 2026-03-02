import { distance } from '../game/targeting';
import type { Character, World } from '../game/world';

/** 마지막으로 때리거나 맞은 뒤 이만큼은 싸우는 중으로 본다. */
const FIGHT_MS = 3000;
/** 1칸 안에 다른 사람이 이만큼 있으면 어느 몸이 나인지 고르기 어렵다. */
const CROWD = 2;

export function isFighting({ attackAt, hurtAt }: Character, now: number): boolean {
  return now - Math.max(attackAt, hurtAt) < FIGHT_MS;
}

/**
 * 싸우는 동안에는 바로 위 칸의 몬스터와 그 체력을 가리지 않게 내 이름을 감춘다.
 * 사람이 몰리면 나를 찾을 수 있는 것이 먼저다.
 */
export function showsMyName({ self, me, entities }: World, now: number): boolean {
  if (!self || !isFighting(self, now)) return true;
  let near = 0;
  for (const { kind, motion } of entities.values()) {
    if (kind === 'player' && distance(me, motion) <= 1) near += 1;
    if (near >= CROWD) return true;
  }
  return false;
}
