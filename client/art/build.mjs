import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { packAtlas } from './lib/atlas.mjs';
import { encodeIndexed } from './lib/png.mjs';
import { RGBA } from './palette.mjs';
import { drawPreview } from './preview.mjs';
import { drawScene } from './scene.mjs';
import { collectFrames } from './sprites/index.mjs';

const MAX_ATLAS_BYTES = 300 * 1024;
const FACINGS = ['down', 'up', 'side'];
const EFFECT_COUNTS = { slash: 4, hit: 3, fire: 5, ice: 4, heal: 4, guard: 3, slam: 4, slam_warning: 2, levelup: 4 };

const readData = (name) => JSON.parse(readFileSync(new URL(`../../shared/data/${name}.json`, import.meta.url), 'utf8'));
const numbered = (base, count) => Array.from({ length: count }, (_, i) => `${base}/${i}`);

const { tiles } = readData('tiles');
const { jobs } = readData('jobs');
const { boss, monsters } = readData('monsters');
const { items } = readData('items');
const { skills } = readData('skills');

const frames = collectFrames(items);

const required = [
  ...tiles.map(({ name }) => `tile/${name}`),
  ...tiles.filter(({ walkable }) => walkable).map(({ name }) => `tile/${name}#1`),
  ...jobs.flatMap(({ key }) => [
    ...FACINGS.flatMap((facing) => numbered(`player/${key}/${facing}`, 3)),
    ...FACINGS.map((facing) => `player/${key}/attack/${facing}`),
  ]),
  'player/dead',
  ...monsters.flatMap(({ key }) => numbered(`monster/${key}`, 2)),
  ...numbered(`boss/${boss.key}`, 2),
  ...items.map(({ key }) => `item/${key}`),
  ...['hp_potion', 'mp_potion', 'gold'].map((key) => `item/${key}`),
  ...skills.map(({ key }) => `skill/${key}`),
  ...Object.entries(EFFECT_COUNTS).flatMap(([key, count]) => numbered(`fx/${key}`, count)),
  ...['shadow', 'target', 'chat_tail'].map((key) => `ui/${key}`),
];
const missing = required.filter((name) => !frames.has(name));
if (missing.length > 0) throw new Error(`그림이 없는 이름: ${missing.join(', ')}`);
for (const [name, { canvas }] of frames) {
  if (name.startsWith('tile/') && (canvas.width !== 16 || canvas.height !== 16 || canvas.pixels.includes(0))) {
    throw new Error(`${name}: 타일은 빈칸 없는 16×16이어야 한다`);
  }
}

const { atlas, json } = packAtlas(frames, 'atlas.png');
const png = encodeIndexed(atlas.width, atlas.height, atlas.pixels, RGBA);
if (png.length > MAX_ATLAS_BYTES) throw new Error(`atlas.png가 ${png.length}바이트로 한도 ${MAX_ATLAS_BYTES}를 넘는다`);

const publicDir = new URL('../public/art/', import.meta.url);
mkdirSync(publicDir, { recursive: true });
writeFileSync(new URL('atlas.png', publicDir), png);
writeFileSync(new URL('atlas.json', publicDir), `${JSON.stringify(json)}\n`);
writeFileSync(new URL('preview.png', import.meta.url), drawPreview(frames));
writeFileSync(new URL('scene.png', import.meta.url), drawScene(frames));

console.log(`그림 ${frames.size}장, atlas.png ${atlas.width}×${atlas.height}, ${(png.length / 1024).toFixed(1)}KB`);
