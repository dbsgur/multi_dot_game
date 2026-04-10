import monsterData from '@shared/data/monsters.json' with { type: 'json' };
import type { Aura } from '../game/aura';
import { ITEMS, SKILLS, WEAPONS, weaponOf } from '../game/data';
import { FX, type FxArt, type FxKind } from '../game/fx';
import { describeStatus } from '../game/status';
import { TILES } from '../game/tiles';
import { Dir, StatusKind } from '../net/protocol';

/** 그림 이름은 모두 여기서 만든다. 이름 규칙은 `client/art/README.md`에 있다. */

export interface Frame {
  x: number;
  y: number;
  w: number;
  h: number;
  /** 0~1. 칸에 놓을 때의 기준점. */
  anchorX: number;
  anchorY: number;
}

/** 오라 하나의 장면들이 같은 간격으로 놓인 그림. 아틀라스와 따로 받는다. */
export interface AuraStrip {
  /** 장면 하나의 크기. */
  w: number;
  h: number;
  columns: number;
  frames: number;
  /** 장면 안에서 발이 놓이는 곳. */
  footX: number;
  footY: number;
}

interface AtlasJson {
  frames: Record<
    string,
    {
      frame: { x: number; y: number; w: number; h: number };
      anchor?: { x: number; y: number };
    }
  >;
  auras: Record<string, AuraStrip>;
}

const FACING: Readonly<Record<number, string>> = {
  [Dir.Down]: 'down',
  [Dir.Up]: 'up',
  [Dir.Left]: 'side',
  [Dir.Right]: 'side',
};

/** 그림자의 이름과 폭. 넓은 것부터. */
const SHADOWS = [
  ['ui/shadow#5', 56], ['ui/shadow#4', 44],
  ['ui/shadow#3', 34], ['ui/shadow#2', 28], ['ui/shadow#1', 22], ['ui/shadow', 16],
] as const;
export const TARGET = 'ui/target';
export const GHOST = 'player/dead';

/** `kind`는 무기의 종류 1~9. */
export function playerName(kind: number, dir: number, frame: number): string {
  return `player/${weaponOf(kind).key}/${FACING[dir]}/${frame}`;
}

export function attackName(kind: number, dir: number): string {
  return `player/${weaponOf(kind).key}/attack/${FACING[dir]}`;
}

const PERSON = 'player/';
const EDGE = 'edge/';

/** 사람 그림 `name`에서 무기가 보이는 자리를 담은 그림의 이름. */
export function edgeName(name: string): string {
  return EDGE + name.slice(PERSON.length);
}

export function monsterName(key: string, frame: number): string {
  return `${key === monsterData.boss.key ? 'boss' : 'monster'}/${key}/${frame}`;
}

/** 몸의 폭의 70%쯤 되는 그림자. 보스의 그림에는 그림자가 이미 들어 있어 가장 작은 것을 깐다. */
export function shadowName(name: string, width: number): string {
  const [least] = SHADOWS.at(-1)!;
  if (name.startsWith('boss/')) return least;
  return SHADOWS.find(([, shadow]) => shadow <= width * 0.75)?.[0] ?? least;
}

export function fxName(kind: FxKind, frame: number): string {
  return `fx/${kind}/${frame}`;
}

/** 불꽃이 없으면 null. 검은 오라는 크기마다 그림이 다르다. */
export function auraName({ flame, size }: Pick<Aura, 'flame' | 'size'>): string | null {
  return flame === 'black' ? `black_${size * 100}` : flame;
}

/** 독의 비의 빗줄기 무늬. 사방으로 이어진다. 차례로 넘기는 장이 아니라 앞뒤로 겹치는 두 층이다. */
export const RAIN = { near: 'fx/venom/0', far: 'fx/venom/1' };

export function skillIcon(key: string): string {
  return `skill/${key}`;
}

/** `key`는 `items.json`의 이름이나 `hp_potion`, `mp_potion`, `gold`. */
export function itemIcon(key: string): string {
  return `item/${key}`;
}

export type UiIcon = 'bag' | 'swap' | 'shop' | 'anvil' | 'report' | 'lock' | 'focus';

export function uiIcon(name: UiIcon): string {
  return `ui/${name}`;
}

/** `kind`는 `StatusKind`의 값. 모르는 번호면 null. */
export function statusIcon(kind: number): string | null {
  const status = describeStatus(kind);
  return status && `status/${status.key}`;
}

/** 옆모습은 왼쪽만 그려져 있다. */
export function isMirrored(dir: number): boolean {
  return dir === Dir.Right;
}

/** 원래 그림과 빠진 그림의 대용을 한 장에 모은 것. */
export class Sheet {
  private readonly variants = new Map<string, string[]>();

  constructor(
    readonly canvas: HTMLCanvasElement,
    private readonly frames: ReadonlyMap<string, Frame>,
    readonly auras: Readonly<Record<string, AuraStrip>>,
  ) {}

  has(name: string): boolean {
    return this.frames.has(name);
  }

  /** 시트 전체의 색. 읽는 데 시간이 걸리고 여러 번 읽으면 브라우저가 느리다고 알리므로, 한 번 읽어 여럿이 나눠 쓴다. */
  readPixels(): ImageData {
    const { width, height } = this.canvas;
    return this.canvas.getContext('2d')!.getImageData(0, 0, width, height);
  }

  frame(name: string): Frame {
    const frame = this.frames.get(name);
    if (!frame) throw new Error(`그림이 없습니다: ${name}`);
    return frame;
  }

  /** 살아 있는 사람을 그리는 그림의 이름들. */
  people(): string[] {
    return [...this.frames.keys()].filter((name) => name.startsWith(PERSON) && name !== GHOST);
  }

  /** 그 가운데 무기가 보이는 자리의 그림이 있는 것들. 대용 그림에는 없다. */
  armedPeople(): string[] {
    return this.people().filter((name) => this.frames.has(edgeName(name)));
  }

  /** `name`, `name#1`, `name#2`… 중 하나를 칸 좌표로 고른다. 그림이 없으면 null. */
  variantAt(name: string, x: number, y: number): string | null {
    let names = this.variants.get(name);
    if (!names) {
      names = [];
      for (let next = name; this.frames.has(next); next = `${name}#${names.length}`) {
        names.push(next);
      }
      this.variants.set(name, names);
    }
    return names[scramble(x, y) % names.length] ?? null;
  }
}

/** 이웃한 칸이 비슷한 값을 갖지 않게 좌표를 섞는다. */
function scramble(x: number, y: number): number {
  let hash = Math.imul(x, 0x27d4eb2d) ^ Math.imul(y, 0x165667b1);
  hash = Math.imul(hash ^ (hash >>> 15), 0x85ebca6b);
  return (hash ^ (hash >>> 13)) >>> 0;
}

export async function loadSheet(baseUrl: string): Promise<Sheet> {
  const atlas = await loadAtlas(baseUrl).catch(() => null);
  const frames = new Map<string, Frame>();
  for (const [name, { frame, anchor }] of Object.entries(atlas?.json.frames ?? {})) {
    frames.set(name, { ...frame, anchorX: anchor?.x ?? 0, anchorY: anchor?.y ?? 0 });
  }
  const missing = requiredNames().filter((name) => !frames.has(name));
  if (missing.length > 0) console.warn(`대용 그림을 씁니다: ${missing.join(', ')}`);
  return compose(atlas?.image ?? null, frames, missing, atlas?.json.auras ?? {});
}

async function loadAtlas(baseUrl: string): Promise<{ json: AtlasJson; image: ImageBitmap }> {
  const load = async (file: string) => {
    const response = await fetch(`${baseUrl}art/${file}`);
    if (!response.ok) throw new Error(`${file}: ${response.status}`);
    return response;
  };
  const [json, image] = await Promise.all([
    load('atlas.json').then((response) => response.json() as Promise<AtlasJson>),
    load('atlas.png')
      .then((response) => response.blob())
      .then((blob) => createImageBitmap(blob)),
  ]);
  return { json, image };
}

function requiredNames(): string[] {
  const people = WEAPONS.flatMap(({ id }) =>
    [Dir.Down, Dir.Up, Dir.Left].flatMap((dir) => [
      attackName(id, dir),
      ...[0, 1, 2].map((n) => playerName(id, dir, n)),
    ]),
  );
  const monsters = [...monsterData.monsters, monsterData.boss].flatMap(({ key }) =>
    [0, 1].map((n) => monsterName(key, n)),
  );
  const effects = (Object.keys(FX) as FxKind[]).flatMap((kind) =>
    Array.from({ length: FX[kind].frames }, (_, n) => fxName(kind, n)),
  );
  const icons = [
    ...[...ITEMS.values()].map(({ key }) => itemIcon(key)),
    ...['hp_potion', 'mp_potion', 'gold'].map(itemIcon),
    ...[...SKILLS.values()].map(({ key }) => skillIcon(key)),
    ...Object.values(StatusKind).map((kind) => statusIcon(kind)!),
    ...(['bag', 'swap', 'shop', 'anvil', 'report', 'lock', 'focus'] as const).map(uiIcon),
  ];
  return [
    ...TILES.map(({ name, ground }) => `${ground ? 'prop' : 'tile'}/${name}`),
    ...people, ...monsters, ...effects, ...Object.values(RAIN), ...icons, ...SHADOWS.map(([name]) => name), TARGET, GHOST,
  ];
}

const CELL = 48;
const COLUMNS = 16;

function compose(
  image: ImageBitmap | null,
  frames: Map<string, Frame>,
  missing: string[],
  auras: Record<string, AuraStrip>,
): Sheet {
  const canvas = document.createElement('canvas');
  const top = image?.height ?? 0;
  const rows = Math.ceil(missing.length / COLUMNS);
  canvas.width = Math.max(image?.width ?? 0, rows > 0 ? COLUMNS * CELL : 0);
  canvas.height = top + rows * CELL;
  const ctx = canvas.getContext('2d')!;
  if (image) ctx.drawImage(image, 0, 0);
  missing.forEach((name, i) => {
    const x = (i % COLUMNS) * CELL;
    const y = top + Math.floor(i / COLUMNS) * CELL;
    frames.set(name, drawSubstitute(ctx, name, x, y));
  });
  return new Sheet(canvas, frames, auras);
}

function drawSubstitute(ctx: CanvasRenderingContext2D, name: string, x: number, y: number): Frame {
  const rect = (color: string, dx: number, dy: number, w: number, h: number) => {
    ctx.fillStyle = color;
    ctx.fillRect(x + dx, y + dy, w, h);
  };
  const standing = { anchorX: 0.5, anchorY: 1 };
  const [group, key, facing, index] = name.split('/');
  if (group === 'tile' || group === 'prop') {
    rect(TILES.find((tile) => tile.name === key)!.color, 0, 0, 16, 16);
    return { x, y, w: 16, h: 16, ...(group === 'prop' ? standing : { anchorX: 0, anchorY: 0 }) };
  }
  if (group === 'fx') {
    rect('#f9e294', 4, 4, 8, 8);
    const { stands }: Partial<FxArt> = FX[key as FxKind] ?? {};
    return { x, y, w: 16, h: 16, anchorX: 0.5, anchorY: stands ? 1 : 0.5 };
  }
  if (group === 'item' || group === 'skill' || group === 'status' || (group === 'ui' && !isGroundMark(name))) {
    rect('#7d6498', 1, 1, 14, 14);
    return { x, y, w: 16, h: 16, anchorX: 0, anchorY: 0 };
  }
  if (name === GHOST) {
    rect('#fbf5e3', 4, 6, 8, 12);
    return { x, y, w: 16, h: 24, ...standing };
  }
  if (group === 'player') {
    rect('#312c3d', 4, 1, 8, 8);
    if (facing !== 'up') rect('#f3cea6', facing === 'down' ? 5 : 4, 4, facing === 'down' ? 6 : 5, 4);
    rect('#394868', 3, 9, 10, 9);
    rect('#1d1a26', 4, 18, 3, index === '1' ? 4 : 6);
    rect('#1d1a26', 9, 18, 3, index === '2' ? 4 : 6);
    return { x, y, w: 16, h: 24, ...standing };
  }
  if (isGroundMark(name)) {
    rect(name === TARGET ? '#e08d64' : 'rgb(29 26 38 / 35%)', 2, 2, 12, 4);
    return { x, y, w: 16, h: 8, anchorX: 0.5, anchorY: 0.5 };
  }
  const size = group === 'boss' ? CELL : 16;
  const squash = facing === '1' ? 2 : 0;
  rect('#533f69', 1, 4 + squash, size - 2, size - 4 - squash);
  rect('#fbf5e3', 4, 7 + squash, 2, 2);
  return { x, y, w: size, h: size, ...standing };
}

function isGroundMark(name: string): boolean {
  return name === TARGET || SHADOWS.some(([shadow]) => shadow === name);
}
