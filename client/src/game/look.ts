import lookData from '@shared/data/looks.json' with { type: 'json' };

/** 고를 수 있는 것 하나. 색에는 단추에 칠할 `color`가 있다. */
export interface LookOption {
  key: string;
  name: string;
  color?: string;
}

/** 모습을 이루는 것들. 값은 `shared/data/looks.json`의 그 목록에서의 번호다. */
export interface LookParts {
  race: number;
  sex: number;
  hair: number;
  hairColor: number;
  outfit: number;
  outfitColor: number;
}

export type LookField = keyof LookParts;

interface Field {
  key: LookField;
  name: string;
  options: readonly LookOption[];
  /** 묶은 값에서 차지하는 자리. */
  shift: number;
  bits: number;
}

/** 서버와 같은 차례로 한 수에 묶는다. 나머지 비트는 0이다. */
export const LOOK_FIELDS: readonly Field[] = [
  { key: 'race', name: '인종', options: lookData.races, shift: 0, bits: 2 },
  { key: 'sex', name: '성별', options: lookData.sexes, shift: 2, bits: 1 },
  { key: 'hair', name: '머리', options: lookData.hairs, shift: 3, bits: 5 },
  { key: 'hairColor', name: '머리 색', options: lookData.hair_colors, shift: 8, bits: 4 },
  { key: 'outfit', name: '옷', options: lookData.outfits, shift: 12, bits: 2 },
  { key: 'outfitColor', name: '옷 색', options: lookData.outfit_colors, shift: 14, bits: 4 },
];

/** 아무것도 고르지 않은 기본 모습. */
export const DEFAULT_LOOK = 0;

const USED = LOOK_FIELDS.reduce((mask, { shift, bits }) => mask | (((1 << bits) - 1) << shift), 0);

export function packLook(parts: LookParts): number {
  return LOOK_FIELDS.reduce((look, { key, shift }) => look | (parts[key] << shift), 0) >>> 0;
}

/** 목록에 없는 번호는 첫 번째 것으로 읽는다. 그릴 때 멈추지 않게 하려는 것이다. */
export function unpackLook(look: number): LookParts {
  const entries = LOOK_FIELDS.map(({ key, shift, bits, options }) => {
    const value = (look >>> shift) & ((1 << bits) - 1);
    return [key, value < options.length ? value : 0] as const;
  });
  return Object.fromEntries(entries) as unknown as LookParts;
}

/** 서버가 받아 주는 값인지. */
export function isValidLook(look: number): boolean {
  if (!Number.isInteger(look) || look < 0 || look > 0xffffffff) return false;
  if ((look & ~USED) !== 0) return false;
  return LOOK_FIELDS.every(({ shift, bits, options }) => ((look >>> shift) & ((1 << bits) - 1)) < options.length);
}

/** `random`은 0 이상 1 미만의 수를 내준다. */
export function randomLook(random: () => number = Math.random): number {
  const entries = LOOK_FIELDS.map(({ key, options }) => [key, Math.floor(random() * options.length)] as const);
  return packLook(Object.fromEntries(entries) as unknown as LookParts);
}

/** "인간 남, 짧은 머리 검정, 저고리 쪽빛"처럼 읽어 주는 말. */
export function describeLook(look: number): string {
  const parts = unpackLook(look);
  const name = (key: LookField) => LOOK_FIELDS.find((field) => field.key === key)!.options[parts[key]]!.name;
  return [
    `${name('race')} ${name('sex')}`,
    `${name('hair')} ${name('hairColor')}`,
    `${name('outfit')} ${name('outfitColor')}`,
  ].join(', ');
}
