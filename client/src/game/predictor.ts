import { DELTA, type Pose, STEP_MS, Tween } from './motion';

/** 서버가 한 사람에게 줄 세워 주는 이동 요청 수와 같다. 걸음이 빠르면 다섯까지 길어진다. */
const MAX_UNACKED = 3;
const MOST_UNACKED = 5;
/** 서버가 늦게 온 걸음을 봐주는 시간. */
const STEP_SLACK_MS = 300;

/** 한 칸에 `stepMs`가 걸리는 사람이 답을 기다리며 보내 둘 수 있는 걸음 수. */
export function unackedRoom(stepMs: number): number {
  const late = Math.ceil(STEP_SLACK_MS / stepMs) + 1;
  return Math.min(Math.max(late, MAX_UNACKED), MOST_UNACKED);
}
/** 프레임 경계 때문에 생긴 이 정도 틈은 이어 걷는 것으로 보고 메운다. */
const CONTINUOUS_GAP_MS = 50;
const CORRECTION_MS = 100;
const CORRECTION_TILES = 3;

export interface StepRequest {
  seq: number;
  dir: number;
}

interface Unacked {
  seq: number;
  x: number;
  y: number;
  /** 막힌 쪽으로 방향만 바꾸는 요청. 서버는 이것도 거절로 답한다. */
  turn: boolean;
}

/** 내 캐릭터. 누르는 즉시 움직이고 서버의 답으로 확인한다. */
export class Predictor {
  /** 서버가 모두 받아들인다고 볼 때의 칸. */
  x = 0;
  y = 0;
  dir = 0;
  /** 서버가 마지막으로 알려 준 칸. */
  confirmedX = 0;
  confirmedY = 0;
  /** 한 칸 걷는 시간. 이동 은혜만큼 짧아진다. */
  stepMs = STEP_MS;

  private readonly tween = new Tween(0, 0);
  private unacked: Unacked[] = [];
  private seq = 1;
  /**
   * 서버가 거절하면 줄에 남은 요청도 거절하지만, 거절한 뒤에 도착한 요청은 처리한다.
   * 어느 쪽인지 알 수 없으므로 보낸 요청의 답을 모두 받을 때까지 새로 걷지 않는다.
   */
  private settling = false;

  constructor(private readonly isWalkable: (x: number, y: number) => boolean) {}

  /** 접속할 때마다 `seq`가 1부터 다시 시작한다. */
  spawn(x: number, y: number, dir: number): void {
    this.seq = 1;
    this.dir = dir;
    this.teleport(x, y);
  }

  teleport(x: number, y: number): void {
    this.x = x;
    this.y = y;
    this.confirmedX = x;
    this.confirmedY = y;
    this.unacked = [];
    this.settling = false;
    this.tween.jumpTo(x, y);
  }

  /** 한순간에 옮겨 간 것을 `ms` 동안 미끄러지듯 보여 준다. */
  slide(x: number, y: number, ms: number, now: number): void {
    const { x: fromX, y: fromY } = this.tween.at(now);
    this.teleport(x, y);
    this.tween.jumpTo(fromX, fromY);
    this.tween.moveTo(x, y, now, ms);
  }

  /** 지금 `dir`로 걸을 수 있으면 화면에서 먼저 움직이고, 서버에 보낼 요청을 돌려준다. */
  step(dir: number, now: number): StepRequest | null {
    const room = unackedRoom(this.stepMs);
    const busy = this.settling || this.unacked.length >= room || now < this.tween.end;
    // 방향 바꾸기가 거절되면 뒤따라간 걸음까지 거절되므로 답을 받고 나서 걷는다.
    if (busy || this.unacked.at(-1)?.turn) return null;
    const [dx, dy] = DELTA[dir]!;
    const turn = !this.isWalkable(this.x + dx, this.y + dy);
    if (turn && dir === this.dir) return null;
    if (!turn) {
      const start = now - this.tween.end < CONTINUOUS_GAP_MS ? this.tween.end : now;
      this.x += dx;
      this.y += dy;
      this.tween.moveTo(this.x, this.y, start, this.stepMs);
    }
    this.dir = dir;
    const seq = this.seq;
    this.seq = (seq + 1) & 0xffff;
    this.unacked.push({ seq, x: this.x, y: this.y, turn });
    return { seq, dir };
  }

  ack(seq: number, x: number, y: number, ok: boolean, now: number): void {
    const index = this.unacked.findIndex((step) => step.seq === seq);
    // 순간이동 전에 보낸 요청의 답이다.
    if (index < 0) return;
    const expected = this.unacked[index]!;
    this.unacked.splice(0, index + 1);
    this.confirmedX = x;
    this.confirmedY = y;
    const agreed = (ok || expected.turn) && expected.x === x && expected.y === y;
    if (this.settling || !agreed) {
      this.correct(x, y, now);
      this.settling = this.unacked.length > 0;
    }
  }

  pose(now: number): Pose {
    return { ...this.tween.at(now), dir: this.dir };
  }

  private correct(x: number, y: number, now: number): void {
    if (x === this.x && y === this.y) return;
    const shown = this.tween.at(now);
    this.x = x;
    this.y = y;
    const distance = Math.max(Math.abs(shown.x - x), Math.abs(shown.y - y));
    if (distance <= CORRECTION_TILES) this.tween.moveTo(x, y, now, CORRECTION_MS);
    else this.tween.jumpTo(x, y);
  }
}
