import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { drawAuraPreview } from './aura-preview.mjs';
import { drawAuras } from './aura.mjs';
import { packAtlas } from './lib/atlas.mjs';
import { packStrip } from './lib/paint.mjs';
import { drawLooks, samplePeople } from './looks.mjs';
import { encodeIndexed, encodeRgba } from './lib/png.mjs';
import { PALETTE, RGBA } from './palette.mjs';
import { drawPreview } from './preview.mjs';
import { drawScene } from './scene.mjs';
import { armsOf } from './sprites/heroes/arms.mjs';
import { HAIR_COLORS } from './sprites/heroes/hairs.mjs';
import { GEAR_KEYS, LOOK_KEYS, WEAPON_KEYS } from './sprites/heroes/index.mjs';
import { OUTFIT_COLORS } from './sprites/heroes/outfits.mjs';
import { collectFrames } from './sprites/index.mjs';

const MAX_ATLAS_BYTES = 400 * 1024;
const AURA_COLUMNS = 12;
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

/** 데이터 폴더 하나를 읽는다. 없는 파일은 빈 목록으로 본다. */
function readData(directory) {
  const read = (name) => {
    const file = new URL(`${name}.json`, directory);
    return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : {};
  };
  return {
    tiles: read('tiles').tiles ?? [],
    zones: read('zones').zones ?? [],
    weapons: read('weapons').weapons ?? [],
    looks: read('looks'),
    boss: read('monsters').boss,
    monsters: read('monsters').monsters ?? [],
    items: read('items').items ?? [],
    skills: read('skills').skills ?? [],
  };
}

function requiredNames({ tiles, zones, boss, monsters, items, skills }) {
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
    ...monsters.flatMap(({ key }) => numbered(`monster/${key}`, 2)),
    ...(boss ? numbered(`boss/${boss.key}`, 2) : []),
    ...items.map(({ key }) => `item/${key}`),
    ...skills.map(({ key }) => `skill/${key}`),
    ...lasting.map(({ kind }) => `status/${kind}`),
    ...(skills.some(({ lasts_ms }) => lasts_ms) ? ['status/rain'] : []),
  ];
}

/**
 * 사람 그림이 데이터와 맞는지 본다. 모습의 번호는 `looks.json`의 순서라서 그림의 순서가 하나라도 다르면 엉뚱한 모습이 나온다.
 * 색 단추의 색은 그 색으로 칠한 그림의 가운데 밝기와 같아야 한다. 무기와 갑옷과 장신구는 모두 몸에 갖춘 그림이 있어야 한다.
 */
function checkPeople(all) {
  const swatches = {
    hair_colors: HAIR_COLORS.map(({ tones }) => PALETTE[tones[1]]),
    outfit_colors: OUTFIT_COLORS.map(({ cloth }) => PALETTE[cloth[1]]),
  };
  const kinds = new Map(all.flatMap(({ weapons }) => weapons).map(({ id, key }) => [id, key]));
  for (const { weapons, looks, items } of all) {
    const unarmed = weapons.map(({ key }) => key).filter((key) => !WEAPON_KEYS.includes(key));
    if (unarmed.length > 0) throw new Error(`든 자세가 없는 무기: ${unarmed.join(', ')}`);
    // 무기는 종류와 단계와 등급으로 재료를 찾는다. 재료가 없으면 여기서 던진다.
    for (const { weapon, tier, grade } of items.filter(({ slot }) => slot === 'weapon')) armsOf(kinds.get(weapon), tier, grade);
    const bare = items
      .filter(({ slot, key }) => (slot === 'armor' && !GEAR_KEYS.armors.includes(key)) || (slot === 'accessory' && !GEAR_KEYS.accessories.includes(key)))
      .map(({ key }) => key);
    if (bare.length > 0) throw new Error(`입은 그림이 없는 장비: ${bare.join(', ')}`);
    for (const [list, drawn] of Object.entries(LOOK_KEYS)) {
      if (!looks[list]) continue;
      const listed = looks[list].map(({ key }) => key);
      if (listed.join() !== drawn.join()) {
        throw new Error(`looks.json의 ${list}가 그림과 다르다: ${listed.join(', ')} ≠ ${drawn.join(', ')}`);
      }
      looks[list].forEach(({ key, color }, i) => {
        const painted = swatches[list]?.[i];
        if (painted && color !== painted) throw new Error(`looks.json의 ${list} ${key}의 색 ${color}가 그림의 ${painted}와 다르다`);
      });
    }
  }
}

const shared = readData(new URL('../../shared/data/', import.meta.url));
if (!shared.tiles.length || !shared.monsters.length || !shared.weapons.length) throw new Error('shared/data를 읽지 못했다');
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
checkPeople(sources);
for (const [name, { canvas }] of frames) {
  if (name.startsWith('tile/') && (canvas.width !== 16 || canvas.height !== 16 || canvas.pixels.includes(0))) {
    throw new Error(`${name}: 타일은 빈칸 없는 16×16이어야 한다`);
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
// 검토용 그림에는 묶음에 없는 산 사람도 몇 명 세운다.
const staged = new Map([...frames, ...samplePeople()]);
writeFileSync(new URL('preview.png', import.meta.url), drawPreview(frames));
writeFileSync(new URL('looks.png', import.meta.url), drawLooks());
writeFileSync(new URL('scene.png', import.meta.url), drawScene(staged));
writeFileSync(new URL('auras.png', import.meta.url), drawAuraPreview(staged, auraFrames));

console.log(`그림 ${frames.size}장, atlas.png ${atlas.width}×${atlas.height}, ${(png.length / 1024).toFixed(1)}KB`);
console.log(`오라 ${auraFrames.size}가지, 모두 ${(auraBytes / 1024).toFixed(1)}KB`);
