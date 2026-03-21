import { readFileSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { WorldMap } from '../../src/game/map';
import { DELTA } from '../../src/game/motion';
import { distance } from '../../src/game/targeting';
import { self } from './player';

export const map = new WorldMap(
  new Uint8Array(readFileSync(new URL('../../../shared/map.bin', import.meta.url))),
);

const KEYS = ['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight'];

/** 한 걸음마다 다시 찾으므로 둘레 이만큼만 살핀다. */
const SEARCH = 64;

interface Spot {
  x: number;
  y: number;
}

/** 진짜 유저처럼 방향키를 눌러 걷는다. `goal`은 부를 때마다 다시 물어보고, null이면 멈춘다. */
export async function walk(page: Page, goal: (at: Spot) => Promise<Spot | null>): Promise<void> {
  let held: number | null = null;
  const hold = async (dir: number | null) => {
    if (dir === held) return;
    if (held !== null) await page.keyboard.up(KEYS[held]!);
    if (dir !== null) await page.keyboard.down(KEYS[dir]!);
    held = dir;
  };
  for (;;) {
    const at = await self(page);
    const to = await goal(at);
    if (!to) break;
    await hold(firstStep(at, to));
    await page.waitForTimeout(40);
  }
  await hold(null);
}

/** `to`까지 가장 짧은 길의 첫걸음. 도착지에서부터 거꾸로 퍼져 나간다. */
function firstStep(from: Spot, to: Spot): number | null {
  if (distance(from, to) > SEARCH) throw new Error(`너무 멀다: ${to.x}, ${to.y}`);
  const side = SEARCH * 2 + 1;
  const index = ({ x, y }: Spot) => (y - from.y + SEARCH) * side + (x - from.x + SEARCH);
  const seen = new Uint8Array(side * side);
  seen[index(to)] = 1;
  let edge = [to];
  while (edge.length > 0) {
    const next: Spot[] = [];
    for (const { x, y } of edge) {
      for (const dir of [0, 1, 2, 3]) {
        const [dx, dy] = DELTA[dir]!;
        const back = { x: x - dx, y: y - dy };
        if (back.x === from.x && back.y === from.y) return dir;
        if (distance(from, back) > SEARCH || seen[index(back)] || !map.isWalkable(back.x, back.y)) continue;
        seen[index(back)] = 1;
        next.push(back);
      }
    }
    edge = next;
  }
  return null;
}
