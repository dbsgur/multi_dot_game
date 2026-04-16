/** 팔레트 번호로 칠한 그림. 0은 투명이고 색은 `palette.mjs`의 `RGBA`에서 찾는다. */
export interface Canvas {
  readonly width: number;
  readonly height: number;
  readonly pixels: Uint8Array;
}

/** `shared/data/looks.json`의 순서로 적은 번호들. */
export interface LookParts {
  race: number;
  sex: number;
  hair: number;
  hairColor: number;
  outfit: number;
  outfitColor: number;
}

/** 갖춘 장비. `shared/data/items.json`의 id다. 갑옷과 장신구는 0이면 안 낀 것이고, 목록에 없거나 그 칸의 것이 아니어도 안 낀 것으로 그린다. */
export interface Gear {
  weapon: number;
  armor: number;
  accessory: number;
}

export type Facing = 'down' | 'up' | 'side';

/**
 * 그림 한 장. `anchor`(0~1)는 발의 자리, 곧 몸의 아래 가운데다. 몸은 16×24 안에 서고 망토, 날개, 후광, 무기와 그 빛은
 * 그 밖으로 나가므로, 그림의 크기는 모습과 장비마다 다르고 `anchor.x`도 가운데가 아닐 수 있다.
 */
export interface Picture {
  canvas: Canvas;
  anchor: { x: number; y: number };
}

/**
 * 한 사람이 장비를 갖춘 그림. 방향마다 서 있기, 걷기 1, 걷기 2의 석 장과 공격 한 장이다. `side`는 왼쪽을 본다.
 * 한 방향의 걷는 그림 석 장은 크기와 `anchor`가 같다. 걷는 그림은 커도 32×32이고, 공격 그림은 무기가 나간 만큼 더 넓다(높이는 32까지).
 */
export type Figure = Record<Facing, readonly [Picture, Picture, Picture]> & {
  attack: Record<Facing, Picture>;
};

/**
 * `look`의 모습을 한 사람이 `gear`를 갖춘 그림.
 * 같은 모습과 장비로 다시 부르면 같은 그림이 나온다. 목록에 없는 모습의 번호를 주거나 `gear.weapon`이 무기가 아니면 던진다.
 */
export function figureOf(look: LookParts, gear: Gear): Figure;

/** 그릴 수 있는 모습의 이름들. `shared/data/looks.json`의 목록과 순서까지 같다. */
export const LOOK_KEYS: Readonly<
  Record<'races' | 'sexes' | 'hairs' | 'hair_colors' | 'outfits' | 'outfit_colors', readonly string[]>
>;

/** 든 자세가 있는 무기의 `key`들. */
export const WEAPON_KEYS: readonly string[];

/** 몸에 갖춘 그림이 있는 갑옷과 장신구의 `key`들. */
export const GEAR_KEYS: Readonly<Record<'armors' | 'accessories', readonly string[]>>;

/** `canvas`와 같은 크기로, 무기가 보이는 자리만 칠한 그림. 둘레의 선과 안쪽이 다른 색이다. 무기의 빛은 들어 있지 않다. */
export function edgeOf(canvas: Canvas): Canvas;
