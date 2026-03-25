/** 이 레벨이 되면 가입을 한 번 권한다. */
const NUDGE_LEVEL = 5;
/** 마지막으로 싸운 지 이만큼 지나야 끼어든다. 안전지대면 바로 된다. */
const CALM_MS = 5000;
/** 레벨이 오르면 전념 안내가 먼저 뜬다. 그것을 읽을 시간을 준다. */
const AFTER_LEVEL_UP_MS = 8000;

export interface Moment {
  now: number;
  guest: boolean;
  level: number;
  inTown: boolean;
  dead: boolean;
}

/** 가입을 권할 때인지 정한다. 한 번 권하면 다시 하지 않는다. */
export class Nudge {
  private foughtAt = -Infinity;
  private levelUpAt = -Infinity;

  /** `done`은 이 캐릭터에게 이미 권했는지. */
  constructor(private done: boolean) {}

  fought(now: number): void {
    this.foughtAt = now;
  }

  levelUp(now: number): void {
    this.levelUpAt = now;
  }

  /** 지금 권해야 하면 true. 그 뒤로는 늘 false다. */
  due({ now, guest, level, inTown, dead }: Moment): boolean {
    if (this.done || !guest || level < NUDGE_LEVEL || dead) return false;
    if (now - this.levelUpAt < AFTER_LEVEL_UP_MS) return false;
    if (!inTown && now - this.foughtAt < CALM_MS) return false;
    this.done = true;
    return true;
  }
}
