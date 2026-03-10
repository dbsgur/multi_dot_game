import { type Pose, TICK_MS, Tween } from './motion';

/** 이보다 멀리 떨어진 갱신은 걸어서 따라가지 않고 바로 옮긴다. */
const SNAP_TILES = 4;
const CORRECTION_MS = 80;

export interface Gait {
  /** 한 칸 가는 시간. */
  stepMs: number;
  /**
   * 걸음 간격이 고르지 않을 때 메울 수 있는 시간. 플레이어의 걸음은 도착한 때에 따라
   * 3틱 대신 4틱이나 2틱 간격으로 처리되므로, 그만큼 늦게 그려야 멈칫거리지 않는다.
   */
  slackMs: number;
}

/** 한 칸에 `stepMs`가 걸리는 사람의 걸음. */
export function walkingGait(stepMs: number): Gait {
  // 틱으로 나누어떨어지지 않으면 한 틱과 두 틱을 번갈아 오므로 반 틱을 더 메워야 고르다.
  return { stepMs, slackMs: stepMs % TICK_MS === 0 ? TICK_MS : TICK_MS * 1.5 };
}

interface Waypoint {
  x: number;
  y: number;
  dir: number;
  start: number;
  end: number;
}

/** 다른 캐릭터의 움직임. 0.1초마다 오는 칸 좌표를 매 프레임 부드럽게 잇는다. */
export class RemoteMotion {
  /** 마지막으로 다른 칸에 간 것을 안 때. */
  movedAt = -Infinity;
  private readonly tween: Tween;
  private readonly queue: Waypoint[] = [];
  private lastTick: number;
  /** 늦게 온 갱신 때문에 생긴 화면 위치 차이. 짧은 시간에 걸쳐 0으로 줄인다. */
  private errorX = 0;
  private errorY = 0;
  private sampledAt = 0;

  constructor(
    tick: number,
    x: number,
    y: number,
    private dir: number,
    private gait: Gait,
  ) {
    // 서버는 나타난 칸을 먼저 쓰고 같은 틱에 걸은 걸음을 이어서 쓴다.
    this.lastTick = tick - 1;
    this.tween = new Tween(x, y);
  }

  /** 마지막으로 알려진 칸. */
  get x(): number {
    return this.queue.at(-1)?.x ?? this.tween.toX;
  }

  get y(): number {
    return this.queue.at(-1)?.y ?? this.tween.toY;
  }

  /** `at`은 이 틱을 화면에 보여 줄 수 있는 가장 이른 시각. 더 오래된 틱은 뒤바뀐 것이라 버린다. */
  push(tick: number, x: number, y: number, dir: number, at: number, now: number): void {
    if (tick <= this.lastTick) return;
    this.lastTick = tick;
    this.advance(now);
    const distance = Math.max(Math.abs(x - this.x), Math.abs(y - this.y));
    if (distance > 0) this.movedAt = now;
    if (distance > SNAP_TILES) {
      this.jump(x, y);
      this.dir = dir;
      return;
    }
    const before = this.tween.at(now);
    this.queue.push({ x, y, dir, ...this.schedule(at, distance > 0) });
    this.advance(now);
    const after = this.tween.at(now);
    this.errorX += before.x - after.x;
    this.errorY += before.y - after.y;
    if (Math.max(Math.abs(this.errorX), Math.abs(this.errorY)) > SNAP_TILES) {
      this.errorX = 0;
      this.errorY = 0;
    }
  }

  teleport(tick: number, x: number, y: number): void {
    this.lastTick = Math.max(this.lastTick, tick);
    this.jump(x, y);
  }

  /** 한순간에 옮겨 간 것을 `ms` 동안 미끄러지듯 보여 준다. */
  slide(tick: number, x: number, y: number, ms: number, now: number): void {
    const { x: fromX, y: fromY } = this.sample(now);
    this.teleport(tick, x, y);
    this.tween.jumpTo(fromX, fromY);
    this.tween.moveTo(x, y, now, ms);
  }

  /** 느려지거나 빨라져 한 칸 가는 시간이 바뀐다. */
  pace(gait: Gait): void {
    this.gait = gait;
  }

  sample(now: number): Pose {
    this.advance(now);
    const decay = Math.exp(-Math.max(0, now - this.sampledAt) / CORRECTION_MS);
    this.sampledAt = now;
    this.errorX *= decay;
    this.errorY *= decay;
    const { x, y, frame, walking } = this.tween.at(now);
    return { x: x + this.errorX, y: y + this.errorY, dir: this.dir, frame, walking };
  }

  private schedule(at: number, walks: boolean): Pick<Waypoint, 'start' | 'end'> {
    const { stepMs, slackMs } = this.gait;
    const previousEnd = this.queue.at(-1)?.end ?? this.tween.end;
    if (!walks) {
      const start = Math.max(previousEnd, at);
      return { start, end: start };
    }
    // 이어 걷는 중이면 앞 걸음이 끝나는 대로 가고, 서 있다가 걸으면 흔들림을 메울 여유를 두고 출발한다.
    const continuous = at - previousEnd < stepMs;
    const start = continuous
      ? Math.min(Math.max(previousEnd, at), at + slackMs)
      : at + slackMs;
    return { start, end: start + stepMs };
  }

  private advance(now: number): void {
    while (this.queue[0] && this.queue[0].start <= now) {
      const { x, y, dir, start, end } = this.queue.shift()!;
      this.dir = dir;
      if (end > start) this.tween.moveTo(x, y, start, end - start);
    }
  }

  private jump(x: number, y: number): void {
    this.queue.length = 0;
    this.tween.jumpTo(x, y);
    this.errorX = 0;
    this.errorY = 0;
  }
}
