export type EffectKind = 'slash' | 'hit' | 'spark' | 'fire' | 'ice' | 'heal' | 'levelup';

/** 잠깐 보였다 사라지는 그림 하나. 좌표는 칸 단위다. */
export interface Effect<Owner> {
  kind: EffectKind;
  /** `owner`가 있으면 그 캐릭터를 따라다니고 `x`, `y`는 쓰지 않는다. */
  owner: Owner | null;
  x: number;
  y: number;
  /** 보이는 동안 옮겨 가는 거리. */
  dx: number;
  dy: number;
  /** 왼쪽을 보는 그림을 돌리는 각도(라디안). */
  angle: number;
  start: number;
  end: number;
}

export type NumberTone = 'dealt' | 'strong' | 'taken' | 'healed' | 'gained';

/** 캐릭터 위로 떠오르는 글자. */
export interface FloatingText {
  text: string;
  tone: NumberTone;
  x: number;
  y: number;
  /** 한자리에 여럿이 떠도 겹치지 않게 옆으로 비키는 순번. */
  lane: number;
  start: number;
  end: number;
}

const DURATION: Readonly<Record<EffectKind, number>> = {
  slash: 200,
  hit: 180,
  spark: 110,
  fire: 450,
  ice: 2000,
  heal: 600,
  levelup: 900,
};
const TEXT_MS = 900;
const LANES = 3;
/** 탭이 뒤로 가 있거나 싸움이 몰려도 쌓이는 양이 정해져 있다. */
const MAX_EFFECTS = 160;
const MAX_TEXTS = 40;

/** 전투 중에 잠깐 보이는 것들. 만든 시각만 남기고, 그림과 움직임은 그리는 쪽이 정한다. */
export class Effects<Owner> {
  readonly list: Effect<Owner>[] = [];
  readonly texts: FloatingText[] = [];
  private readonly lanes = new Map<NumberTone, number>();

  add(
    kind: EffectKind,
    start: number,
    place: Partial<Omit<Effect<Owner>, 'kind' | 'start' | 'end'>>,
    duration = DURATION[kind],
  ): void {
    if (this.list.length >= MAX_EFFECTS) this.list.shift();
    this.list.push({
      kind, owner: null, x: 0, y: 0, dx: 0, dy: 0, angle: 0, ...place, start, end: start + duration,
    });
  }

  write(text: string, tone: NumberTone, x: number, y: number, start: number): void {
    if (this.texts.length >= MAX_TEXTS) this.texts.shift();
    const lane = ((this.lanes.get(tone) ?? 0) + 1) % LANES;
    this.lanes.set(tone, lane);
    this.texts.push({ text, tone, x, y, lane, start, end: start + TEXT_MS });
  }

  /** 끝난 것을 치운다. */
  prune(now: number): void {
    dropEnded(this.list, now);
    dropEnded(this.texts, now);
  }

  clear(): void {
    this.list.length = 0;
    this.texts.length = 0;
  }
}

function dropEnded(items: { end: number }[], now: number): void {
  let kept = 0;
  for (const item of items) if (item.end > now) items[kept++] = item;
  items.length = kept;
}
