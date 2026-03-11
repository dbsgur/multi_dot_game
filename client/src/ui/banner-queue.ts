/** `learned`는 새 스킬이 열리거나 전념이 쌓인 레벨업. */
export type BannerTone = 'zone' | 'danger' | 'levelup' | 'learned' | 'reborn' | 'victory' | 'rare' | 'notice';

/** 배너 하나로 알릴 것. */
export interface News {
  tone: BannerTone;
  title: string;
  details: readonly string[];
}

interface Timing {
  showMs: number;
  /** 앞 배너에 밀려 이만큼 기다렸으면 이미 낡은 소식이라 버린다. */
  patienceMs: number;
}

export const TIMING: Readonly<Record<BannerTone, Timing>> = {
  // 늦게 뜨면 이미 지나온 곳의 이름이다.
  zone: { showMs: 3200, patienceMs: 5000 },
  danger: { showMs: 3200, patienceMs: 15_000 },
  levelup: { showMs: 3200, patienceMs: 15_000 },
  // 오래 기다린 새 스킬의 이름과 키를 읽을 시간.
  learned: { showMs: 6000, patienceMs: 15_000 },
  reborn: { showMs: 6000, patienceMs: 15_000 },
  victory: { showMs: 3200, patienceMs: 15_000 },
  rare: { showMs: 3200, patienceMs: 15_000 },
  // 싸우면서 100자를 읽을 시간. 놓쳐도 대화창에 남아 있다.
  notice: { showMs: 6000, patienceMs: 15_000 },
};

/** 배너는 한 번에 하나만 뜬다. 겹치면 온 차례대로 이어서 보여 주고, 너무 밀린 것은 버린다. */
export class BannerQueue {
  private shown: { news: News; until: number } | null = null;
  private waiting: { news: News; at: number }[] = [];

  add(news: News, now: number): void {
    this.waiting.push({ news, at: now });
  }

  /** 지금 보일 것. 프레임마다 부른다. 탭이 뒤에 있는 동안 온 것은 돌아왔을 때 낡았는지 따진다. */
  current(now: number): News | null {
    if (this.shown && now < this.shown.until) return this.shown.news;
    this.waiting = this.waiting.filter(({ news, at }) => now - at < TIMING[news.tone].patienceMs);
    const next = this.waiting.shift();
    this.shown = next ? { news: next.news, until: now + TIMING[next.news.tone].showMs } : null;
    return this.shown?.news ?? null;
  }
}
