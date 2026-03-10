import { Dir } from '../net/protocol';

export const TICK_MS = 100;
/** 이동 은혜가 없는 플레이어가 한 칸 걷는 시간. */
export const STEP_MS = 300;
/** 한 칸이 이보다 짧으면 걷는 그림만 쓴다. 칸마다 서 있는 그림을 끼우면 떨려 보인다. */
const STRIDE_MS = 200;

export interface Pose {
  /** 칸 단위. 걷는 동안에는 소수다. */
  x: number;
  y: number;
  dir: number;
  /** 0은 서 있기, 1과 2는 걷기 그림. */
  frame: 0 | 1 | 2;
  /** 다음 칸으로 가는 중. 걷는 중에도 `frame`은 0일 수 있다. */
  walking: boolean;
}

export const DELTA: Readonly<Record<number, readonly [dx: number, dy: number]>> = {
  [Dir.Down]: [0, 1],
  [Dir.Up]: [0, -1],
  [Dir.Left]: [-1, 0],
  [Dir.Right]: [1, 0],
};

/** 멀리 떨어진 축을 따라 바라본다. 제자리면 `fallback`. */
export function facing(dx: number, dy: number, fallback: number): number {
  if (dx === 0 && dy === 0) return fallback;
  if (Math.abs(dx) >= Math.abs(dy)) return dx < 0 ? Dir.Left : Dir.Right;
  return dy < 0 ? Dir.Up : Dir.Down;
}

/** 그림이 거꾸로 서지 않게, 반대쪽은 돌리지 않고 뒤집는다. */
export interface Turn {
  turn: number;
  flipX: boolean;
}

/** 왼쪽을 보는 그림을 `dir` 쪽으로 돌린다. */
export function turnFromLeft(dir: number): Turn {
  const [dx, dy] = DELTA[dir]!;
  return { turn: (-dy * Math.PI) / 2, flipX: dx > 0 };
}

/** 오른쪽을 보는 그림을 (`dx`, `dy`) 쪽으로 돌린다. */
export function turnFromRight(dx: number, dy: number): Turn {
  return dx < 0 ? { turn: Math.atan2(-dy, -dx), flipX: true } : { turn: Math.atan2(dy, dx), flipX: false };
}

interface Leg {
  fromX: number;
  fromY: number;
  toX: number;
  toY: number;
  start: number;
  duration: number;
}

/** 두 칸 사이를 일정한 속도로 잇는 움직임 하나. */
export class Tween {
  private leg: Leg;

  constructor(x: number, y: number) {
    this.leg = { fromX: x, fromY: y, toX: x, toY: y, start: 0, duration: 0 };
  }

  get end(): number {
    return this.leg.start + this.leg.duration;
  }

  get toX(): number {
    return this.leg.toX;
  }

  get toY(): number {
    return this.leg.toY;
  }

  /** `start` 시점의 위치에서 이어서 움직인다. */
  moveTo(x: number, y: number, start: number, duration: number): void {
    const from = this.at(start);
    this.leg = { fromX: from.x, fromY: from.y, toX: x, toY: y, start, duration };
  }

  jumpTo(x: number, y: number): void {
    this.leg = { fromX: x, fromY: y, toX: x, toY: y, start: 0, duration: 0 };
  }

  at(now: number): Omit<Pose, 'dir'> {
    const { fromX, fromY, toX, toY, duration } = this.leg;
    if (now >= this.end) return { x: toX, y: toY, frame: 0, walking: false };
    const t = Math.max(0, (now - this.leg.start) / duration);
    // 한 칸의 앞 절반에만 발을 내딛고, 칸마다 발을 바꾼다.
    const frame = t >= 0.5 && duration >= STRIDE_MS ? 0 : (toX + toY) % 2 === 0 ? 1 : 2;
    return { x: fromX + (toX - fromX) * t, y: fromY + (toY - fromY) * t, frame, walking: true };
  }
}
