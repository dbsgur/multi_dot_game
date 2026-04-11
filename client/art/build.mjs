import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { drawAuraPreview } from './aura-preview.mjs';
import { drawAuras } from './aura.mjs';
import { packAtlas } from './lib/atlas.mjs';
import { packStrip } from './lib/paint.mjs';
import { encodeIndexed, encodeRgba } from './lib/png.mjs';
import { RGBA } from './palette.mjs';
import { drawPreview } from './preview.mjs';
import { drawScene } from './scene.mjs';
import { collectFrames } from './sprites/index.mjs';

const MAX_ATLAS_BYTES = 400 * 1024;
const AURA_COLUMNS = 12;
const FACINGS = ['down', 'up', 'side'];
const EFFECT_COUNTS = {
  slash: 4, hit: 3, fire: 5, ice: 4, heal: 4, guard: 3, slam: 4, slam_warning: 2, levelup: 4,
  arc: 4, line: 4, line_tip: 4, whirl: 4, whirl_small: 4, whirl_large: 4, thrust: 3, fist: 3,
  arrow: 2, bolt_fire: 3, bolt_ice: 3, bolt_orb: 3, thunder: 4, meteor: 5, stone: 4, rain: 4, quake: 4,
  poison: 4, blood: 3, petals: 4, moon: 3, dash: 3,
  buff: 4, debuff: 4, shield: 3, taunt: 4, stun: 3, mana: 4, revive: 5,
  crescent: 4, cut: 4, cut_tip: 4, rend: 4, fracture: 4, fracture_tip: 4, beam: 7, beam_tip: 7, crest: 7, glint: 4,
  pillar: 5, pillar_top: 5, volley: 5, palm: 5, venom: 2, venom_splash: 4,
};
const UI_NAMES = ['shadow', 'shadow#1', 'shadow#2', 'shadow#3', 'shadow#4', 'shadow#5', 'target', 'chat_tail', 'bag', 'swap', 'shop', 'anvil', 'report', 'lock', 'focus'];

const numbered = (base, count) => Array.from({ length: count }, (_, i) => `${base}/${i}`);
const playerNames = (key) => [
  ...FACINGS.flatMap((facing) => numbered(`player/${key}/${facing}`, 3)),
  ...FACINGS.map((facing) => `player/${key}/attack/${facing}`),
];

/** 데이터 폴더 하나를 읽는다. 없는 파일은 빈 목록으로 본다. */
function readData(directory) {
  const read = (name) => {
    const file = new URL(`${name}.json`, directory);
    return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : {};
  };
  return {
    tiles: read('tiles').tiles ?? [],
    zones: read('zones').zones ?? [],
    looks: read('weapons').weapons ?? [],
    boss: read('monsters').boss,
    monsters: read('monsters').monsters ?? [],
    items: read('items').items ?? [],
    skills: read('skills').skills ?? [],
  };
}

function requiredNames({ tiles, zones, looks, boss, monsters, items, skills }) {
  const lasting = skills.flatMap(({ effects }) => effects ?? []).filter(({ ms }) => ms > 0);
  const npcs = tiles.filter(({ npc }) => npc);
  // 처음 시작하는 마을의 상인은 색을 바꾸지 않은 그림이다.
  const towns = zones.filter(({ safe }) => safe).slice(1);
  return [
    ...tiles.map(({ name, ground }) => `${ground ? 'prop' : 'tile'}/${name}`),
    ...tiles.filter(({ building }) => building).flatMap(({ name }) => ['ridge', 'front', 'front#1'].map((part) => `prop/${name}_${part}`)),
    ...tiles.filter(({ walkable }) => walkable).map(({ name }) => `tile/${name}#1`),
    ...tiles.filter(({ hole }) => hole).map(({ name }) => `tile/${name}_edge`),
    ...tiles.filter(({ pair }) => pair).map(({ name }) => `prop/${name}#1`),
    ...npcs.flatMap(({ name }) => [`prop/${name}`, ...towns.map(({ key }) => `prop/${name}_${key}`)]),
    ...looks.flatMap(({ key }) => playerNames(key)),
    ...looks.flatMap(({ key }) => playerNames(key).map((name) => name.replace('player/', 'edge/'))),
    ...monsters.flatMap(({ key }) => numbered(`monster/${key}`, 2)),
    ...(boss ? numbered(`boss/${boss.key}`, 2) : []),
    ...items.map(({ key }) => `item/${key}`),
    ...skills.map(({ key }) => `skill/${key}`),
    ...lasting.map(({ kind }) => `status/${kind}`),
    ...(skills.some(({ lasts_ms }) => lasts_ms) ? ['status/rain'] : []),
  ];
}

const shared = readData(new URL('../../shared/data/', import.meta.url));
if (!shared.tiles.length || !shared.monsters.length || !shared.looks.length) throw new Error('shared/data를 읽지 못했다');
const sources = [shared];
if (process.env.ART_DATA) {
  const extra = readData(pathToFileURL(`${resolve(process.env.ART_DATA)}/`));
  if (requiredNames(extra).length === 0) throw new Error(`ART_DATA에 읽을 데이터가 없다: ${process.env.ART_DATA}`);
  sources.push(extra);
}

const items = new Map(sources.flatMap((source) => source.items).map((item) => [item.key, item]));
const lands = new Map(sources.flatMap((source) => source.tiles).filter(({ edge }) => edge > 0).map((tile) => [tile.name, tile]));
const frames = collectFrames([...items.values()], [...lands.values()]);

const required = [
  ...sources.flatMap(requiredNames),
  'player/dead',
  ...['hp_potion', 'mp_potion', 'gold'].map((key) => `item/${key}`),
  ...Object.entries(EFFECT_COUNTS).flatMap(([key, count]) => numbered(`fx/${key}`, count)),
  ...UI_NAMES.map((key) => `ui/${key}`),
];
const missing = new Set(required.filter((name) => !frames.has(name)));
if (missing.size > 0) throw new Error(`그림이 없는 이름: ${[...missing].join(', ')}`);
for (const [name, { canvas }] of frames) {
  if (name.startsWith('tile/') && (canvas.width !== 16 || canvas.height !== 16 || canvas.pixels.includes(0))) {
    throw new Error(`${name}: 타일은 빈칸 없는 16×16이어야 한다`);
  }
  if (name.startsWith('player/') && (canvas.height !== 24 || (canvas.width !== 16 && !name.includes('/attack/')))) {
    throw new Error(`${name}: 캐릭터는 16×24이고 공격 그림만 옆으로 넓어질 수 있다`);
  }
}

const { atlas, json } = packAtlas(frames, 'atlas.png');
const png = encodeIndexed(atlas.width, atlas.height, atlas.pixels, RGBA);
if (png.length > MAX_ATLAS_BYTES) throw new Error(`atlas.png가 ${png.length}바이트로 한도 ${MAX_ATLAS_BYTES}를 넘는다`);

const publicDir = new URL('../public/art/', import.meta.url);
mkdirSync(new URL('aura/', publicDir), { recursive: true });
writeFileSync(new URL('atlas.png', publicDir), png);

// 환생을 거듭한 사람을 만날 때만 쓰므로 한 장으로 묶지 않고 저마다 떼어 둔다. 놓는 법만 atlas.json에 함께 적는다.
const auraFrames = drawAuras();
const auras = {};
let auraBytes = 0;
for (const [name, paints] of auraFrames) {
  const { pixels, width, height, ...layout } = packStrip(paints, AURA_COLUMNS);
  const strip = encodeRgba(width, height, pixels);
  writeFileSync(new URL(`aura/${name}.png`, publicDir), strip);
  auras[name] = layout;
  auraBytes += strip.length;
}
writeFileSync(new URL('atlas.json', publicDir), `${JSON.stringify({ ...json, auras })}\n`);
writeFileSync(new URL('preview.png', import.meta.url), drawPreview(frames));
writeFileSync(new URL('scene.png', import.meta.url), drawScene(frames));
writeFileSync(new URL('auras.png', import.meta.url), drawAuraPreview(frames, auraFrames));

console.log(`그림 ${frames.size}장, atlas.png ${atlas.width}×${atlas.height}, ${(png.length / 1024).toFixed(1)}KB`);
console.log(`오라 ${auraFrames.size}가지, 모두 ${(auraBytes / 1024).toFixed(1)}KB`);
