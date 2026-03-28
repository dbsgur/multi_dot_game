import type { Pose } from '../game/motion';
import { TILE_PX } from './viewport';

/** 서 있는 사람 그림의 크기. 휘두르는 무기까지 세면 때릴 때마다 겹쳤다 말았다 한다. */
const PERSON = { width: 16, height: 24 };
const FADE_MS = 150;

type Place = Pick<Pose, 'x' | 'y'>;

/**
 * 나보다 앞에 그려지는 그림이 나를 가리는지. `size`는 그 그림의 크기이고, 모두 발이 칸의 아래 가운데에 놓인다.
 * 옆으로 한 픽셀이 닿는 것은 치지 않는다. 그림의 가장자리는 대개 비어 있다.
 */
export function covers(front: Place, size: { width: number; height: number }, me: Place): boolean {
  const aside = Math.abs(front.x - me.x) * TILE_PX;
  const below = (front.y - me.y) * TILE_PX;
  return below > 0 && below < size.height && aside < (size.width + PERSON.width) / 2 - 1;
}

/** 둘의 그림이 거의 포개지는지. 그러면 한 사람의 이름이 다른 사람의 것으로 보인다. */
export function overlaps(a: Place, b: Place): boolean {
  return Math.abs(a.x - b.x) < 0.5 && Math.abs(a.y - b.y) < 0.5;
}

/** 0과 1 사이를 부드럽게 오가는 값. */
export class Fade {
  value = 0;
  private at = -Infinity;

  constructor(private readonly ms = FADE_MS) {}

  toward(on: boolean, now: number): void {
    const step = (now - this.at) / this.ms;
    this.at = now;
    this.value = Math.min(1, Math.max(0, this.value + (on ? step : -step)));
  }
}
