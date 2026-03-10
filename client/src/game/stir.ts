/** 내 필살기가 화면 전체에 주는 것. 시각은 `performance.now()` 기준이다. */
export interface Stir {
  /** 땅이 어두워지는 동안. 그 위의 싸움이 또렷해 보인다. */
  start: number;
  end: number;
  /** 화면이 흔들리기 시작하는 때. */
  shakeAt: number;
  /** 흔들리는 폭. 그림 픽셀. */
  shakePx: number;
}

const DUSK_IN_MS = 110;
const DUSK_OUT_MS = 320;
export const SHAKE_MS = 380;
/** 한 번 오가는 시간. 가로와 세로가 달라야 한 줄로만 떨지 않는다. */
const SWAY_MS = { x: 92, y: 74 };

/** 땅이 어두워진 정도(0~1). 겹치면 더 어두운 쪽을 따라 깜빡이지 않는다. */
export function duskOf(stirs: readonly Stir[], now: number): number {
  let most = 0;
  for (const { start, end } of stirs) {
    most = Math.max(most, Math.min(1, (now - start) / DUSK_IN_MS, (end - now) / DUSK_OUT_MS));
  }
  return most;
}

/** 화면을 옮겨 그릴 거리. 그림 픽셀이고 언제나 정수다. */
export function shakeOf(stirs: readonly Stir[], now: number): { x: number; y: number } {
  let px = 0;
  let age = 0;
  for (const { shakeAt, shakePx } of stirs) {
    const t = (now - shakeAt) / SHAKE_MS;
    if (t < 0 || t >= 1 || shakePx * (1 - t) <= px) continue;
    px = shakePx * (1 - t);
    age = now - shakeAt;
  }
  const sway = (ms: number) => Math.round(px * Math.sin((age / ms) * Math.PI * 2)) || 0;
  return { x: sway(SWAY_MS.x), y: sway(SWAY_MS.y) };
}
