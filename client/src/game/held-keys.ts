import { STEP_MS } from './motion';
import { Dir } from '../net/protocol';

// 한글 입력 상태에서는 `key`가 달라지므로 자판 위치인 `code`로 본다.
const DIR_BY_CODE: Readonly<Record<string, number>> = {
  ArrowDown: Dir.Down,
  ArrowUp: Dir.Up,
  ArrowLeft: Dir.Left,
  ArrowRight: Dir.Right,
  KeyS: Dir.Down,
  KeyW: Dir.Up,
  KeyA: Dir.Left,
  KeyD: Dir.Right,
};

/** 눌린 이동 키. 여러 개면 마지막에 누른 쪽으로 간다. */
export class HeldKeys {
  private held: string[] = [];
  /** 한 프레임보다 짧게 눌렀다 떼거나 걷는 도중에 눌러도 한 칸은 가게 잠깐 기억한다. */
  private tap: { dir: number; at: number } | null = null;

  /** 이동 키가 아니면 false. */
  press(code: string, now: number): boolean {
    const dir = DIR_BY_CODE[code];
    if (dir === undefined) return false;
    if (!this.held.includes(code)) {
      this.held.push(code);
      this.tap = { dir, at: now };
    }
    return true;
  }

  release(code: string): void {
    this.held = this.held.filter((held) => held !== code);
  }

  clear(): void {
    this.held = [];
    this.tap = null;
  }

  dir(now: number): number | null {
    const last = this.held.at(-1);
    if (last !== undefined) return DIR_BY_CODE[last]!;
    return this.tap && now - this.tap.at < STEP_MS ? this.tap.dir : null;
  }

  /** 한 칸 걸었으면 짧게 누른 기록을 지운다. */
  consumeTap(): void {
    this.tap = null;
  }
}
