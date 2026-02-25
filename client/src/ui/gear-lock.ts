/** 답이 이만큼 오지 않으면 사라진 것으로 본다. 접속이 끊겨도 단추가 잠긴 채로 남지 않는다. */
const ANSWER_MS = 2000;
/**
 * 답이 더 빨리 와도 이만큼은 잠근다.
 * "벗기"가 있던 자리에 "끼우기"가 나타나므로, 두 번 누르면 도로 입게 된다.
 */
const DOUBLE_CLICK_MS = 500;

/** 장비를 바꿔 달라고 보낸 뒤 답이 올 때까지 가방, 상점, 대장간의 단추를 잠근다. */
export class GearLock {
  private askedAt: number | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** 잠기거나 풀릴 때 화면을 다시 그린다. */
  constructor(private readonly onChange: () => void) {}

  get locked(): boolean {
    return this.timer !== undefined;
  }

  /** 아직 답이 오지 않았다. */
  get waiting(): boolean {
    return this.askedAt !== null;
  }

  /** 단추에 붙일 속성. `disabled`로 두면 자판으로 누르던 초점을 잃는다. */
  get attrs(): Record<string, string> {
    return this.locked ? { 'aria-disabled': 'true', 'data-locked': '' } : {};
  }

  asked(): void {
    this.askedAt = performance.now();
    this.unlockAfter(ANSWER_MS);
    this.onChange();
  }

  answered(): void {
    if (this.askedAt === null) return;
    this.unlockAfter(Math.max(0, this.askedAt + DOUBLE_CLICK_MS - performance.now()));
    this.askedAt = null;
  }

  private unlockAfter(ms: number): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = undefined;
      this.askedAt = null;
      this.onChange();
    }, ms);
  }
}
