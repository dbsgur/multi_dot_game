import { Dir } from '../net/protocol';
import { SKILL_REST_MS } from './data';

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

/** 짧게 누른 이동을 기억하는 시간. */
const TAP_MS = 300;
/** 서 있다가 누르면 이만큼 지나야 둘째 칸을 뗀다. 걸음이 빨라도 짧게 누르면 한 칸만 가야 한다. */
const HOLD_MS = 180;

/** 눌린 이동 키. 여러 개면 마지막에 누른 쪽으로 간다. */
export class HeldKeys {
  private held: string[] = [];
  /** 한 프레임보다 짧게 눌렀다 떼거나 걷는 도중에 눌러도 한 칸은 가게 잠깐 기억한다. */
  private tap: { dir: number; at: number } | null = null;
  /** 아무것도 누르지 않다가 처음 누른 때. */
  private startedAt = -Infinity;
  /** 그 뒤로 한 칸이라도 걸었는지. */
  private stepped = false;

  /** 이동 키가 아니면 false. */
  press(code: string, now: number): boolean {
    const dir = DIR_BY_CODE[code];
    if (dir === undefined) return false;
    if (!this.held.includes(code)) {
      if (this.held.length === 0) {
        this.startedAt = now;
        this.stepped = false;
      }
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
    if (this.stepped && now - this.startedAt < HOLD_MS) return null;
    const last = this.held.at(-1);
    if (last !== undefined) return DIR_BY_CODE[last]!;
    return this.tap && now - this.tap.at < TAP_MS ? this.tap.dir : null;
  }

  /** 한 칸 걸었으면 짧게 누른 기록을 지운다. */
  consumeTap(): void {
    this.tap = null;
    this.stepped = true;
  }
}

/** 짧게 누른 공격을 기억하는 시간. 스킬을 쓰고 바로 누른 것도 빠지지 않아야 한다. */
const ATTACK_TAP_MS = SKILL_REST_MS;

/** 공격 단추. 누르고 있으면 계속, 짧게 누르면 한 번 때린다. */
export class HeldAttack {
  private readonly held = new Set<string>();
  private tappedAt = -Infinity;

  /** `source`는 누른 것(자판이나 화면 단추). 새로 눌렸으면 true. */
  press(source: string, now: number): boolean {
    if (this.held.has(source)) return false;
    this.held.add(source);
    this.tappedAt = now;
    return true;
  }

  release(source: string): void {
    this.held.delete(source);
  }

  /** 지금 누르고 있는지. 짧게 눌렀다 뗀 것은 아니다. */
  get isHeld(): boolean {
    return this.held.size > 0;
  }

  clear(): void {
    this.held.clear();
    this.tappedAt = -Infinity;
  }

  wants(now: number): boolean {
    return this.isHeld || now - this.tappedAt < ATTACK_TAP_MS;
  }

  /** 때렸거나 때릴 수 없다고 알렸으면 짧게 누른 기록을 지운다. */
  consumeTap(): void {
    this.tappedAt = -Infinity;
  }
}
