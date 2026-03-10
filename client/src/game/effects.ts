import { FX, type FxKind } from './fx';
import type { Stir } from './stir';
import { SCREEN } from './targeting';

/** 잠깐 보였다 사라지는 그림 하나. 좌표는 칸 단위다. */
export interface Effect<Owner> {
  kind: FxKind;
  /** `owner`가 있으면 그 캐릭터를 따라다니고 `x`, `y`는 쓰지 않는다. */
  owner: Owner | null;
  x: number;
  y: number;
  /** 보이는 동안 옮겨 가는 거리. */
  dx: number;
  dy: number;
  /** 돌리는 각도(라디안). 뒤집은 다음에 돌린다. */
  turn: number;
  flipX: boolean;
  flipY: boolean;
  /** 나와 상관없는 싸움. 화면이 어지럽지 않게 옅게 그린다. */
  faint: boolean;
  start: number;
  end: number;
}

export type EffectLook = Partial<Omit<Effect<never>, 'kind' | 'owner' | 'start' | 'end'>>;

export type NumberTone = 'dealt' | 'strong' | 'swept' | 'taken' | 'healed' | 'gained' | 'ticked' | 'blocked';

/** 캐릭터 위로 떠오르는 글자. */
export interface FloatingText {
  text: string;
  tone: NumberTone;
  /** 옆에 함께 띄우는 이름. 나를 치유해 준 사람. */
  by: string | null;
  x: number;
  y: number;
  /** 한자리에 여럿이 떠도 겹치지 않게 옆으로 비키는 순번. */
  lane: number;
  start: number;
  end: number;
}

const TEXT_MS = 900;
/** 이름은 숫자보다 읽는 데 오래 걸린다. */
const NAMED_TEXT_MS = 1500;
const LANES = 3;
/** 탭이 뒤로 가 있거나 싸움이 몰려도 쌓이는 양이 정해져 있다. */
const MAX_EFFECTS = 240;
const MAX_TEXTS = 40;
/** 이만큼 찼으면 남의 것은 더 그리지 않는다. 여럿이 필살기를 함께 써도 화면이 남의 그림으로 덮이지 않는다. */
const MAX_FAINT = 120;
/** 한꺼번에 여럿을 때린 숫자는 이만큼까지다. 줄어든 내 체력과 얻은 것이 밀려나지 않는다. */
const MAX_SWEPT = 30;

/** 그림을 그릴 화면. */
export interface View {
  /** 가운데에서 가장자리까지의 칸 수. */
  x: number;
  y: number;
  /** 움직임과 번쩍임을 줄여 달라고 했는지. */
  calm: boolean;
}

/** 전투 중에 잠깐 보이는 것들. 만든 시각만 남기고, 그림과 움직임은 그리는 쪽이 정한다. */
export class Effects<Owner> {
  readonly list: Effect<Owner>[] = [];
  readonly texts: FloatingText[] = [];
  readonly stirs: Stir[] = [];
  /** 필살기가 채울 화면. 그리는 쪽이 알려 주기 전에는 가장 넓은 것으로 본다. */
  view: View = { ...SCREEN, calm: false };
  private readonly lanes = new Map<NumberTone, number>();

  add(
    kind: FxKind,
    start: number,
    place: EffectLook & { owner?: Owner },
    duration: number = FX[kind].ms,
  ): void {
    if (place.faint && this.list.length >= MAX_FAINT) return;
    if (this.list.length >= MAX_EFFECTS) this.list.shift();
    this.list.push({
      kind, owner: null, x: 0, y: 0, dx: 0, dy: 0, turn: 0, flipX: false, flipY: false, faint: false,
      ...place, start, end: start + duration,
    });
  }

  write(
    text: string,
    tone: NumberTone,
    { x, y }: { x: number; y: number },
    start: number,
    by: string | null = null,
  ): void {
    if (tone === 'swept' && this.texts.length >= MAX_SWEPT) return;
    if (this.texts.length >= MAX_TEXTS) this.texts.shift();
    const lane = ((this.lanes.get(tone) ?? 0) + 1) % LANES;
    this.lanes.set(tone, lane);
    const end = start + (by === null ? TEXT_MS : NAMED_TEXT_MS);
    this.texts.push({ text, tone, by, x, y, lane, start, end });
  }

  /** 끝난 것을 치운다. */
  prune(now: number): void {
    dropWhere(this.list, ({ end }) => end <= now);
    dropWhere(this.texts, ({ end }) => end <= now);
    dropWhere(this.stirs, ({ end }) => end <= now);
  }

  /** 아직 시작하지 않은 것을 없던 일로 한다. */
  cancel(kind: FxKind, now: number): void {
    dropWhere(this.list, (effect) => effect.kind === kind && effect.start > now);
  }

  clear(): void {
    this.list.length = 0;
    this.texts.length = 0;
    this.stirs.length = 0;
  }
}

function dropWhere<T>(items: T[], drops: (item: T) => boolean): void {
  let kept = 0;
  for (const item of items) if (!drops(item)) items[kept++] = item;
  items.length = kept;
}
