import { StatusKind } from '../net/protocol';

/** 걸려 있는 효과 하나. 시각은 `performance.now()` 기준이다. */
export interface LastingEffect {
  /** `StatusKind`의 값. */
  kind: number;
  /** 실제로 적용된 세기의 백분율. */
  value: number;
  until: number;
  /** 건 사람의 이름. 내가 걸었거나 모르는 사람이면 null. */
  by: string | null;
}

/** 이름과, 받는 쪽에 좋은 효과인지. 그림 이름은 `StatusKind`의 이름과 같다. */
const INFO: Readonly<Record<keyof typeof StatusKind, readonly [name: string, good: boolean]>> = {
  atk_up: ['공격력 증가', true],
  def_up: ['방어력 증가', true],
  atk_down: ['공격력 감소', false],
  def_down: ['방어력 감소', false],
  haste: ['공격 속도 증가', true],
  slow: ['느려짐', false],
  root: ['묶임', false],
  stun: ['기절', false],
  freeze: ['얼어붙음', false],
  burn: ['화상', false],
  bleed: ['출혈', false],
  poison: ['독', false],
  taunt: ['도발', false],
  reduce: ['받는 피해 감소', true],
  shield: ['보호막', true],
  reflect: ['피해 반사', true],
  regen: ['지속 회복', true],
  rain: ['독의 비', true],
};

const KEYS = new Map(
  (Object.keys(StatusKind) as (keyof typeof StatusKind)[]).map((key) => [StatusKind[key] as number, key]),
);

/** 모르는 번호면 null. */
export function describeStatus(
  kind: number,
): { key: keyof typeof StatusKind; name: string; good: boolean } | null {
  const key = KEYS.get(kind);
  if (!key) return null;
  const [name, good] = INFO[key];
  return { key, name, good };
}

/** 걸렸는지만 뜻이 있고 세기는 없는 효과. */
const WITHOUT_VALUE = new Set<string>(['root', 'stun', 'freeze', 'taunt']);

/** "공격력 증가 20%, 달빛" */
export function statusText({ kind, value, by }: LastingEffect): string {
  const info = describeStatus(kind);
  if (!info) return '';
  const strength = value > 0 && !WITHOUT_VALUE.has(info.key) ? ` ${value}%` : '';
  return `${info.name}${strength}${by === null ? '' : `, ${by}`}`;
}

/** 캐릭터 하나에 걸린 효과들. */
export class Statuses {
  private readonly lasting = new Map<number, LastingEffect>();

  /** `ms`가 0이면 푼다. */
  set(kind: number, value: number, ms: number, by: string | null, now: number): void {
    if (ms === 0) this.lasting.delete(kind);
    else this.lasting.set(kind, { kind, value, until: now + ms, by });
  }

  has(name: keyof typeof StatusKind, now: number): boolean {
    return this.valueOf(name, now) !== null;
  }

  /** 걸려 있지 않으면 null. */
  valueOf(name: keyof typeof StatusKind, now: number): number | null {
    const effect = this.lasting.get(StatusKind[name]);
    return effect && now < effect.until ? effect.value : null;
  }

  /** 걸린 순서대로. */
  active(now: number): LastingEffect[] {
    if (this.lasting.size === 0) return [];
    return [...this.lasting.values()].filter(({ until }) => now < until);
  }

  clear(): void {
    this.lasting.clear();
  }
}
