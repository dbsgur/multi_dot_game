import { TICK_MS } from './motion';

/** 받은 시각이 이만큼 흔들려도 움직임이 끊기지 않게 늦춰 그린다. */
const PLAYOUT_DELAY_MS = 80;
/** 서버가 다시 떴거나, 밀려서 틱을 건너뛰었거나, 연결이 멈췄다 풀린 경우. */
const RESYNC_MS = 500;

/** 서버 틱을 브라우저 시각으로 바꾼다. */
export class TickClock {
  private offset: number | null = null;

  observe(tick: number, now: number): void {
    const sample = now - tick * TICK_MS;
    if (this.offset === null || Math.abs(sample - this.offset) > RESYNC_MS) {
      this.offset = sample;
      return;
    }
    // 가장 빨리 도착한 프레임이 실제 간격에 가까우므로 빨라지는 쪽은 바로, 느려지는 쪽은 천천히 따라간다.
    this.offset += (sample - this.offset) * (sample < this.offset ? 0.5 : 0.02);
  }

  timeOf(tick: number): number {
    return tick * TICK_MS + (this.offset ?? 0) + PLAYOUT_DELAY_MS;
  }
}
