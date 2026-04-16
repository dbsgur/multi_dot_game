import itemData from '../../../../shared/data/items.json' with { type: 'json' };
import weaponData from '../../../../shared/data/weapons.json' with { type: 'json' };
import { ARMOR_KEYS } from './armors.mjs';
import { armsOf } from './arms.mjs';
import { beadsRig } from './beads.mjs';
import { bowRig } from './bow.mjs';
import { RACES, SEXES } from './faces.mjs';
import { glaiveRig } from './glaive.mjs';
import { greatShieldRig } from './great-shield.mjs';
import { HAIRS, HAIR_COLORS } from './hairs.mjs';
import { katanaRig } from './katana.mjs';
import { orbRig } from './orb.mjs';
import { OUTFITS, OUTFIT_COLORS } from './outfits.mjs';
import { personOf, remember } from './person.mjs';
import { staffRig } from './staff.mjs';
import { swordShieldRig } from './sword-shield.mjs';
import { TRINKET_KEYS } from './trinkets.mjs';
import { twinBladesRig } from './twin-blades.mjs';

/** 무기 key → 그 무기를 든 자세. 사람을 받아 걷는 그림 아홉 장과 공격 그림 세 장을 돌려준다. */
const RIGS = {
  glaive: glaiveRig,
  katana: katanaRig,
  twin_blades: twinBladesRig,
  great_shield: greatShieldRig,
  sword_shield: swordShieldRig,
  staff: staffRig,
  bow: bowRig,
  orb: orbRig,
  beads: beadsRig,
};

const keys = (list) => list.map(({ key }) => key);

/** 그릴 수 있는 모습의 이름들. `shared/data/looks.json`의 목록과 순서까지 같아야 한다. */
export const LOOK_KEYS = {
  races: keys(RACES),
  sexes: keys(SEXES),
  hairs: keys(HAIRS),
  hair_colors: keys(HAIR_COLORS),
  outfits: keys(OUTFITS),
  outfit_colors: keys(OUTFIT_COLORS),
};

export const WEAPON_KEYS = Object.keys(RIGS);
/** 그림이 있는 갑옷과 장신구의 key들. */
export const GEAR_KEYS = { armors: ARMOR_KEYS, accessories: TRINKET_KEYS };

/** 모습의 번호가 어느 목록의 것인지. */
const FIELDS = [
  ['race', 'races'], ['sex', 'sexes'], ['hair', 'hairs'], ['hairColor', 'hair_colors'],
  ['outfit', 'outfits'], ['outfitColor', 'outfit_colors'],
];
const ITEMS = new Map(itemData.items.map((item) => [item.id, item]));
const KINDS = new Map(weaponData.weapons.map(({ id, key }) => [id, key]));
/** 기억해 두는 그림의 수. 넘으면 오래된 것부터 버린다. */
const KEPT = 256;
const figures = remember(KEPT, (look, { weapon, tier, grade }, armor, trinket) =>
  RIGS[weapon](personOf(look, armor, trinket), armsOf(weapon, tier, grade)),
);

/** `id`가 그 칸(`slot`)에 끼는, 그림이 있는 아이템이면 그 아이템. 아니면 안 낀 것으로 친다. */
const worn = (id, slot, drawn) => {
  const item = ITEMS.get(id);
  return item?.slot === slot && drawn.includes(item.key) ? item : undefined;
};

/** `id`번 무기 아이템의 종류(weapons.json의 key)와 단계와 등급. 무기가 아니면 던진다. */
function weaponOf(id) {
  const item = ITEMS.get(id);
  const weapon = item?.slot === 'weapon' ? KINDS.get(item.weapon) : undefined;
  if (!RIGS[weapon]) throw new Error(`그림이 없는 무기: ${id}`);
  return { weapon, tier: item.tier, grade: item.grade };
}

/**
 * `look`의 모습을 한 사람이 `gear`를 갖춘 그림. 방향마다 걷는 그림 석 장과 공격 그림 한 장이다.
 * `look`은 `shared/data/looks.json`의 순서로 적은 번호들 { race, sex, hair, hairColor, outfit, outfitColor }이고,
 * `gear`는 `shared/data/items.json`의 id들 { weapon, armor, accessory }다. 갑옷과 장신구는 0이면 안 낀 것이다.
 * 게임 화면도 이것을 불러 그 자리에서 그린다. 같은 모습과 장비로 다시 부르면 같은 그림이 나온다.
 */
export function figureOf(look, gear) {
  const arms = weaponOf(gear.weapon);
  for (const [field, list] of FIELDS) {
    if (!Number.isInteger(look[field]) || !(look[field] in LOOK_KEYS[list])) {
      throw new Error(`그림이 없는 모습: ${field} ${look[field]}`);
    }
  }
  const armor = worn(gear.armor, 'armor', ARMOR_KEYS);
  const trinket = worn(gear.accessory, 'accessory', TRINKET_KEYS);
  const key = `${FIELDS.map(([field]) => look[field]).join(',')},${gear.weapon},${armor?.id ?? 0},${trinket?.id ?? 0}`;
  return figures(key, look, arms, armor?.key, trinket?.key);
}

export { edgeOf } from './figure.mjs';
