import itemData from '../../shared/data/items.json' with { type: 'json' };
import weaponData from '../../shared/data/weapons.json' with { type: 'json' };
import { Board } from './lib/board.mjs';
import { label, labelWidth } from './lib/label.mjs';
import { inked, walk } from './sprites/heroes/figure.mjs';
import { GEAR_KEYS, LOOK_KEYS, WEAPON_KEYS, edgeOf, figureOf } from './sprites/heroes/index.mjs';
import { personOf } from './sprites/heroes/person.mjs';

const WIDTH = 1500;
const PAD = 10;
const SCALE = 4;
const GAP = 1;
/** 가장 큰 그림의 높이. 그림은 발을 맞춰 이 높이의 칸 아래쪽에 놓는다. */
const TALLEST = 32;
const LABEL_HEIGHT = 18;
const HEADING_HEIGHT = 40;
const FACINGS = ['down', 'side', 'up'];
const TIERS = [1, 2, 3, 4, 5, 6, 7, 8];
const GRADES = [0, 1];

/** 모든 번호가 0인 모습. 이미 있던 캐릭터가 이 모습이 된다. */
export const PLAIN = { race: 0, sex: 0, hair: 0, hairColor: 0, outfit: 0, outfitColor: 0 };
const at = (list, key) => {
  const i = LOOK_KEYS[list].indexOf(key);
  if (i < 0) throw new Error(`looks: ${list}에 ${key}가 없다`);
  return i;
};
/** 이름으로 적은 모습을 번호로 바꾼다. 적지 않은 것은 0이다. */
export const lookOf = ({ race, sex, hair, hairColor, outfit, outfitColor }) => ({
  race: race ? at('races', race) : 0,
  sex: sex ? at('sexes', sex) : 0,
  hair: hair ? at('hairs', hair) : 0,
  hairColor: hairColor ? at('hair_colors', hairColor) : 0,
  outfit: outfit ? at('outfits', outfit) : 0,
  outfitColor: outfitColor ? at('outfit_colors', outfitColor) : 0,
});

const KINDS = new Map(weaponData.weapons.map(({ id, key }) => [id, key]));
const ITEM_IDS = new Map(itemData.items.map(({ key, id }) => [key, id]));
const idOf = (key) => {
  if (!ITEM_IDS.has(key)) throw new Error(`looks: 아이템 ${key}가 없다`);
  return ITEM_IDS.get(key);
};
/** `weapon` 종류의 `tier`단계 `grade`등급 무기의 id. */
const weaponId = (weapon, tier, grade) => {
  const item = itemData.items.find((it) => it.slot === 'weapon' && KINDS.get(it.weapon) === weapon && it.tier === tier && it.grade === grade);
  if (!item) throw new Error(`looks: ${weapon}의 ${tier}단계 ${grade}등급 무기가 없다`);
  return item.id;
};
/** 단계가 낮은 것부터 늘어놓은 갑옷과 장신구. */
const listed = (slot, drawn) =>
  itemData.items.filter((item) => item.slot === slot && drawn.includes(item.key)).sort((a, b) => a.tier - b.tier || a.id - b.id);
const ARMORS = listed('armor', GEAR_KEYS.armors);
const ACCESSORIES = listed('accessory', GEAR_KEYS.accessories);

/** 검토용으로만 쓰는, 아무것도 들지 않은 사람. */
const unarmed = (look, armor, trinket) => {
  const person = personOf(look, armor, trinket);
  return walk((facing, step, bob) => [inked(...person.parts(facing, step, { bob }))]);
};
const standing = (look, facings = FACINGS, armor, trinket) => facings.map((facing) => unarmed(look, armor, trinket)[facing][0]);

/** 검토용 그림에 쓸, 서로 많이 다른 사람들. */
export const SAMPLES = [
  PLAIN,
  lookOf({ race: 'elf', sex: 'female', hair: 'long', hairColor: 'gold', outfitColor: 'green' }),
  lookOf({ race: 'orc', hair: 'bald', outfit: 'robe', outfitColor: 'gray' }),
  lookOf({ sex: 'female', hair: 'witch', hairColor: 'red', outfit: 'robe', outfitColor: 'black' }),
  lookOf({ hair: 'general', outfitColor: 'jade' }),
  lookOf({ hair: 'hood', outfitColor: 'indigo' }),
  lookOf({ hair: 'gat', outfitColor: 'sky' }),
  lookOf({ hair: 'horned', hairColor: 'red', outfitColor: 'ochre' }),
  lookOf({ hair: 'crusader', outfitColor: 'white' }),
  lookOf({ hair: 'sage', hairColor: 'white', outfit: 'robe', outfitColor: 'plum' }),
  lookOf({ race: 'orc', sex: 'female', hair: 'ponytail', hairColor: 'brown', outfitColor: 'red' }),
  lookOf({ race: 'elf', hair: 'headband', hairColor: 'blue', outfitColor: 'black' }),
];
/** 그 사람들이 갖춘 것: 무기의 단계와 등급, 갑옷, 장신구. 처음 만든 사람부터 끝까지 다 갖춘 사람까지 섞는다. */
const SAMPLE_GEAR = [
  [1, 0], [2, 0, 'leather_armor'], [3, 1, 'fur_armor', 'wish_orb'], [8, 0, 'stardust_cloak', 'rlyeh_tablet'],
  [4, 1, 'azure_dragon_armor', 'haetae_bell'], [2, 1], [3, 0, 'quilted_robe'], [5, 0, 'chain_armor'],
  [5, 1, 'knight_armor', 'unicorn_horn'], [6, 0, 'feather_robe', 'lotus_lamp'], [7, 0, 'black_flame_armor', 'cerberus_collar'],
  [8, 1, 'eclipse_armor', 'eclipse_ring'],
];
const gearOf = (sample, weapon) => {
  const [tier, grade, armor, accessory] = SAMPLE_GEAR[sample];
  return { weapon: weaponId(weapon, tier, grade), armor: armor ? idOf(armor) : 0, accessory: accessory ? idOf(accessory) : 0 };
};
/** 끝까지 다 갖춘 모습들: [사람, 무기, 단계, 등급, 갑옷, 장신구]. */
const FINEST = [
  [0, 'glaive', 8, 1, 'eclipse_armor', 'eclipse_ring'],
  [3, 'staff', 8, 0, 'stardust_cloak', 'rlyeh_tablet'],
  [10, 'katana', 7, 0, 'black_flame_armor', 'cerberus_collar'],
  [2, 'beads', 7, 1, 'underworld_robe', 'fox_bead'],
  [1, 'bow', 6, 1, 'golden_lotus_armor', 'angel_feather'],
  [9, 'orb', 6, 0, 'feather_robe', 'lotus_lamp'],
  [8, 'sword_shield', 8, 1, 'eclipse_armor', 'rlyeh_tablet'],
  [7, 'great_shield', 7, 0, 'black_flame_armor', 'fox_bead'],
  [6, 'twin_blades', 8, 0, 'stardust_cloak', 'eclipse_ring'],
];

function sections() {
  const each = (list, make) => LOOK_KEYS[list].map((key, i) => ({ text: key, pictures: make(i, key) }));
  const all = (look, gear) => {
    const figure = figureOf(look, gear);
    return [...['down', 'up', 'side'].flatMap((facing) => figure[facing]), ...['down', 'up', 'side'].map((facing) => figure.attack[facing])];
  };
  const spots = (pictures) => pictures.map(({ canvas, anchor }) => ({ canvas: edgeOf(canvas), anchor }));
  const plainGear = (weapon) => ({ weapon: weaponId(weapon, 2, 1), armor: 0, accessory: 0 });
  /** 한 종류의 무기를 단계와 등급마다: 정면으로 선 것과 옆으로 치는 것. */
  const tiers = (look, weapon) =>
    TIERS.flatMap((tier) =>
      GRADES.map((grade) => {
        const figure = figureOf(look, { weapon: weaponId(weapon, tier, grade), armor: 0, accessory: 0 });
        return { text: `${tier}${'ab'[grade]}`, pictures: [figure.down[0], figure.attack.side] };
      }),
    );
  return [
    [
      'race and sex',
      LOOK_KEYS.races.flatMap((race, r) =>
        LOOK_KEYS.sexes.map((sex, s) => ({
          text: `${race} ${sex}`,
          pictures: [0, 1].flatMap((outfit) => standing({ ...PLAIN, race: r, sex: s, outfit, hair: at('hairs', 'bald') })),
        })),
      ),
    ],
    [
      'hair',
      each('hairs', (hair) => [
        ...standing({ ...PLAIN, hair }),
        ...standing({ ...SAMPLES[1], hair }),
        ...standing({ ...lookOf({ race: 'orc', hairColor: 'red', outfit: 'robe', outfitColor: 'gray' }), hair }, ['down', 'side']),
      ]),
    ],
    [
      'hair color',
      each('hair_colors', (hairColor) => [
        ...standing({ ...PLAIN, hairColor }, ['down', 'up']),
        ...standing({ ...lookOf({ sex: 'female', hair: 'long' }), hairColor }, ['down', 'up']),
      ]),
    ],
    [
      'outfit color',
      each('outfit_colors', (outfitColor) =>
        [0, 1].flatMap((outfit) => [0, 1].flatMap((sex) => standing({ ...PLAIN, sex, outfit, outfitColor }, ['down', 'up']))),
      ),
    ],
    [
      'armor',
      ARMORS.map(({ key }) => ({
        text: key,
        pictures: [
          ...standing(PLAIN, FACINGS, key),
          ...standing(lookOf({ sex: 'female', hair: 'bob', hairColor: 'brown', outfitColor: 'red' }), ['down', 'up'], key),
        ],
      })),
    ],
    [
      'armor keeps outfit color',
      ['leather_armor', 'knight_armor', 'underworld_robe', 'eclipse_armor'].map((key) => ({
        text: key,
        pictures: LOOK_KEYS.outfit_colors.flatMap((_, outfitColor) => standing({ ...PLAIN, outfitColor }, ['down'], key)),
      })),
    ],
    [
      'accessory',
      ACCESSORIES.map(({ key }) => ({ text: key, pictures: standing(PLAIN, FACINGS, undefined, key) })),
    ],
    ...['glaive', 'katana', 'great_shield', 'sword_shield', 'staff', 'bow', 'orb', 'beads', 'twin_blades'].map((weapon) => [
      `weapon tiers ${weapon}`,
      tiers(PLAIN, weapon),
    ]),
    [
      'finest',
      FINEST.map(([sample, weapon, tier, grade, armor, accessory]) => ({
        text: `${weapon} ${armor}`,
        pictures: all(SAMPLES[sample], { weapon: weaponId(weapon, tier, grade), armor: idOf(armor), accessory: idOf(accessory) }),
      })),
    ],
    ...SAMPLES.slice(0, 2).map((look, i) => [
      `weapons ${i}`,
      WEAPON_KEYS.map((weapon) => ({ text: weapon, pictures: all(look, i === 0 ? plainGear(weapon) : gearOf(i, weapon)) })),
    ]),
    [
      'weapon edge',
      WEAPON_KEYS.map((weapon) => ({ text: weapon, pictures: spots(all(PLAIN, { weapon: weaponId(weapon, 8, 1), armor: 0, accessory: 0 })) })),
    ],
    [
      'samples',
      SAMPLES.map((look, i) => ({ text: `${i}`, pictures: all(look, gearOf(i, WEAPON_KEYS[i % WEAPON_KEYS.length])).slice(0, 9) })),
    ],
  ];
}

/**
 * 검토용 그림에 세울 사람들. 이름은 `person/<SAMPLES의 번호>/<무기>/<down|up|side>/<0|1|2>`와
 * `person/<번호>/<무기>/attack/<방향>`이고, 묶음의 그림처럼 { canvas, anchor }다.
 */
export function samplePeople() {
  const people = new Map();
  SAMPLES.forEach((look, i) => {
    for (const weapon of WEAPON_KEYS) {
      const { attack, ...walks } = figureOf(look, gearOf(i, weapon));
      for (const [facing, list] of Object.entries(walks)) {
        list.forEach((picture, step) => people.set(`person/${i}/${weapon}/${facing}/${step}`, picture));
      }
      for (const [facing, strike] of Object.entries(attack)) people.set(`person/${i}/${weapon}/attack/${facing}`, strike);
    }
  });
  return people;
}

/** 고를 수 있는 모습과 갖출 수 있는 장비를 늘어놓은 검토용 한 장. 게임에는 쓰지 않는다. */
export function drawLooks() {
  const placed = [];
  const bands = [];
  const rowHeight = TALLEST * SCALE + LABEL_HEIGHT + PAD;
  let top = 0;
  for (const [heading, items] of sections()) {
    const start = top;
    placed.push({ canvas: label(heading, 'ink'), x: PAD, y: top + PAD, scale: 4 });
    let [x, y, row] = [PAD, top + HEADING_HEIGHT, 0];
    for (const { text, pictures } of items) {
      const drawn = pictures.reduce((sum, { canvas }) => sum + (canvas.width + GAP) * SCALE, 0);
      const width = Math.max(drawn, labelWidth(text) * 2);
      if (x + width + PAD > WIDTH) [x, y, row] = [PAD, y + row, 0];
      let left = x;
      for (const { canvas } of pictures) {
        placed.push({ canvas, x: left, y: y + (TALLEST - canvas.height) * SCALE, scale: SCALE });
        left += (canvas.width + GAP) * SCALE;
      }
      placed.push({ canvas: label(text, 'ink'), x, y: y + TALLEST * SCALE + 4, scale: 2 });
      x += width + PAD * 2;
      row = rowHeight;
    }
    top = y + row + PAD;
    bands.push([start, top - start]);
  }
  const board = new Board(WIDTH, top, 'ink');
  bands.forEach(([y, height], i) => board.fill(0, y, WIDTH, height, i % 2 ? 'leaf2' : 'leaf3'));
  for (const { canvas, x, y, scale } of placed) board.draw(canvas, x, y, scale);
  return board.toPng();
}
