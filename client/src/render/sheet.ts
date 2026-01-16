import itemData from '@shared/data/items.json' with { type: 'json' };
import jobData from '@shared/data/jobs.json' with { type: 'json' };
import monsterData from '@shared/data/monsters.json' with { type: 'json' };
import tileData from '@shared/data/tiles.json' with { type: 'json' };
import { SKILLS, jobOf } from '../game/data';
import { Dir } from '../net/protocol';
import { TILE_COLORS } from './tile-colors';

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

interface AtlasJson {
  frames: Record<
    string,
    {
      frame: { x: number; y: number; w: number; h: number };
      anchor?: { x: number; y: number };
    }
  >;
}

const FACING: Readonly<Record<number, string>> = {
  [Dir.Down]: 'down',
  [Dir.Up]: 'up',
  [Dir.Left]: 'side',
  [Dir.Right]: 'side',
};

export const SHADOW = 'ui/shadow';
export const TARGET = 'ui/target';
export const GHOST = 'player/dead';

export function playerName(job: number, dir: number, frame: number): string {
  return `player/${jobOf(job).key}/${FACING[dir]}/${frame}`;
}

export function attackName(job: number, dir: number): string {
  return `player/${jobOf(job).key}/attack/${FACING[dir]}`;
}

export function monsterName(key: string, frame: number): string {
  return `${key === monsterData.boss.key ? 'boss' : 'monster'}/${key}/${frame}`;
}

/** 이펙트마다 그림이 몇 장인지. */
export const FX_FRAMES = { slash: 4, hit: 3, fire: 5, ice: 4, heal: 4, guard: 3, levelup: 4 } as const;

export function fxName(kind: keyof typeof FX_FRAMES, frame: number): string {
  return `fx/${kind}/${frame}`;
}

export function skillIcon(key: string): string {
  return `skill/${key}`;
}

/** 기본 공격 단추에는 그 직업이 처음 쓰는 무기를 그린다. */
export function weaponIcon(job: number): string {
  return `item/${itemData.items.find((item) => item.slot === 'weapon' && item.job === job)!.key}`;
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
  ) {}

  has(name: string): boolean {
    return this.frames.has(name);
  }

  frame(name: string): Frame {
    const frame = this.frames.get(name);
    if (!frame) throw new Error(`그림이 없습니다: ${name}`);
    return frame;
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
  return compose(atlas?.image ?? null, frames, missing);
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
  const jobs = jobData.jobs.flatMap(({ id }) => [
    weaponIcon(id),
    ...[Dir.Down, Dir.Up, Dir.Left].flatMap((dir) => [
      attackName(id, dir),
      ...[0, 1, 2].map((n) => playerName(id, dir, n)),
    ]),
  ]);
  const monsters = [...monsterData.monsters, monsterData.boss].flatMap(({ key }) =>
    [0, 1].map((n) => monsterName(key, n)),
  );
  const effects = Object.entries(FX_FRAMES).flatMap(([kind, count]) =>
    Array.from({ length: count }, (_, n) => fxName(kind as keyof typeof FX_FRAMES, n)),
  );
  const skills = [...SKILLS.values()].map(({ key }) => skillIcon(key));
  return [
    ...tileData.tiles.map(({ name }) => `tile/${name}`),
    ...jobs, ...monsters, ...effects, ...skills, SHADOW, TARGET, GHOST,
  ];
}

const CELL = 48;
const COLUMNS = 16;

function compose(image: ImageBitmap | null, frames: Map<string, Frame>, missing: string[]): Sheet {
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
  return new Sheet(canvas, frames);
}

function drawSubstitute(ctx: CanvasRenderingContext2D, name: string, x: number, y: number): Frame {
  const rect = (color: string, dx: number, dy: number, w: number, h: number) => {
    ctx.fillStyle = color;
    ctx.fillRect(x + dx, y + dy, w, h);
  };
  const standing = { anchorX: 0.5, anchorY: 1 };
  const [group, key, facing, index] = name.split('/');
  if (group === 'tile') {
    rect(TILE_COLORS[key!]!, 0, 0, 16, 16);
    return { x, y, w: 16, h: 16, anchorX: 0, anchorY: 0 };
  }
  if (group === 'fx') {
    rect('#f9e294', 4, 4, 8, 8);
    return { x, y, w: 16, h: 16, anchorX: 0.5, anchorY: key === 'levelup' ? 1 : 0.5 };
  }
  if (name === GHOST) {
    rect('#fbf5e3', 4, 6, 8, 12);
    return { x, y, w: 16, h: 24, ...standing };
  }
  if (group === 'player') {
    rect('#312c3d', 4, 1, 8, 8);
    if (facing !== 'up') rect('#f3cea6', facing === 'down' ? 5 : 4, 4, facing === 'down' ? 6 : 5, 4);
    rect(key === jobData.jobs[0]!.key ? '#8c3739' : '#394868', 3, 9, 10, 9);
    rect('#1d1a26', 4, 18, 3, index === '1' ? 4 : 6);
    rect('#1d1a26', 9, 18, 3, index === '2' ? 4 : 6);
    return { x, y, w: 16, h: 24, ...standing };
  }
  if (name === SHADOW || name === TARGET) {
    rect(name === TARGET ? '#e08d64' : 'rgb(29 26 38 / 35%)', 2, 2, 12, 4);
    return { x, y, w: 16, h: 8, anchorX: 0.5, anchorY: 0.5 };
  }
  const size = group === 'boss' ? CELL : 16;
  const squash = facing === '1' ? 2 : 0;
  rect('#533f69', 1, 4 + squash, size - 2, size - 4 - squash);
  rect('#fbf5e3', 4, 7 + squash, 2, 2);
  return { x, y, w: size, h: size, ...standing };
}
