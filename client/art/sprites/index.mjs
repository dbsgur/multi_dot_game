import { beasts as eastFar } from './beasts/east_far.mjs';
import { beasts as eastNear } from './beasts/east_near.mjs';
import { beasts as heaven } from './beasts/heaven.mjs';
import { beasts as heavenHorse } from './beasts/heaven_horse.mjs';
import { beasts as hell } from './beasts/hell.mjs';
import { beasts as novice } from './beasts/novice.mjs';
import { beasts as space } from './beasts/space.mjs';
import { beasts as westFar } from './beasts/west_far.mjs';
import { beasts as westNear } from './beasts/west_near.mjs';
import { boss } from './boss.mjs';
import { effects } from './fx.mjs';
import { gearIcons } from './gear/index.mjs';
import { deadPlayer } from './heroes/dead.mjs';
import { edgeOf } from './heroes/figure.mjs';
import { heroes } from './heroes/index.mjs';
import { consumables, itemIcon } from './items.mjs';
import { monsters } from './monsters.mjs';
import { props } from './props.mjs';
import { buildings } from './realms/buildings.mjs';
import { fringe } from './realms/fringe.mjs';
import { grounds } from './realms/grounds.mjs';
import { stands } from './realms/stands.mjs';
import { GROUNDED, skillEffects } from './skill-fx.mjs';
import { statusIcons } from './status.mjs';
import { tiles } from './tiles.mjs';
import { ui } from './ui.mjs';
import { ANCHORS, ultimateEffects } from './ultimate-fx.mjs';
import { moveIcons } from './move-icons.mjs';
import { ultimateIcons } from './ultimate-icons.mjs';
import { weaponIcons } from './weapon-icons.mjs';
import { weaponSkillIcons } from './weapon-skills.mjs';

const beasts = {
  ...monsters, ...novice, ...eastNear, ...eastFar, ...westNear, ...westFar, ...heaven, ...heavenHorse, ...hell, ...space,
};

const TOP_LEFT = { x: 0, y: 0 };
const CENTER = { x: 0.5, y: 0.5 };
const FEET = { x: 0.5, y: 1 };

const variantName = (base, i) => (i === 0 ? base : `${base}#${i}`);

/** 이름 → { canvas, anchor }. 이름은 브라우저 코드와의 약속이다. `lands`는 맞닿은 땅 위로 술이 넘어가는 타일들. */
export function collectFrames(items, lands) {
  const frames = new Map();
  const add = (name, canvas, anchor) => {
    if (frames.has(name)) throw new Error(`duplicate frame "${name}"`);
    frames.set(name, { canvas, anchor });
  };

  const floors = { ...tiles, ...grounds };
  const standing = { ...props, ...stands };
  for (const [key, { roof, ridge, front, door }] of Object.entries(buildings)) {
    floors[key] = [roof];
    standing[`${key}_ridge`] = [ridge];
    standing[`${key}_front`] = [front, door];
  }
  for (const [key, list] of Object.entries(floors)) list.forEach((c, i) => add(variantName(`tile/${key}`, i), c, TOP_LEFT));
  for (const [key, list] of Object.entries(standing)) list.forEach((c, i) => add(variantName(`prop/${key}`, i), c, FEET));
  for (const { id, name } of lands) {
    for (const [side, canvas] of Object.entries(fringe(floors[name][0], id))) add(`fringe/${name}/${side}`, canvas, TOP_LEFT);
  }

  add('player/dead', deadPlayer, FEET);
  for (const [weapon, { attack, ...walks }] of Object.entries(heroes)) {
    // 사람 그림마다 무기가 보이는 자리를 같은 크기로 함께 둔다. 강화한 무기의 테두리와 빛이 이 자리를 따른다.
    const person = (pose, canvas, anchor) => {
      add(`player/${weapon}/${pose}`, canvas, anchor);
      add(`edge/${weapon}/${pose}`, edgeOf(canvas), anchor);
    };
    for (const [facing, list] of Object.entries(walks)) list.forEach((c, i) => person(`${facing}/${i}`, c, FEET));
    for (const [facing, { canvas, anchor }] of Object.entries(attack)) person(`attack/${facing}`, canvas, anchor);
  }

  for (const [key, list] of Object.entries(beasts)) list.forEach((c, i) => add(`monster/${key}/${i}`, c, FEET));
  for (const [key, list] of Object.entries(boss)) list.forEach((c, i) => add(`boss/${key}/${i}`, c, FEET));

  for (const { key, grade } of items) {
    const icon = itemIcon(key, grade);
    if (icon) add(`item/${key}`, icon, TOP_LEFT);
  }
  for (const [key, canvas] of Object.entries({ ...weaponIcons, ...gearIcons })) add(`item/${key}`, canvas, TOP_LEFT);
  for (const [key, canvas] of Object.entries(consumables)) add(`item/${key}`, canvas, TOP_LEFT);
  for (const [key, canvas] of Object.entries({ ...weaponSkillIcons, ...ultimateIcons, ...moveIcons })) add(`skill/${key}`, canvas, TOP_LEFT);
  for (const [key, canvas] of Object.entries(statusIcons)) add(`status/${key}`, canvas, TOP_LEFT);

  for (const [key, list] of Object.entries({ ...effects, ...skillEffects })) {
    list.forEach((c, i) => add(`fx/${key}/${i}`, c, key === 'levelup' || GROUNDED.has(key) ? FEET : CENTER));
  }
  for (const [key, list] of Object.entries(ultimateEffects)) list.forEach((c, i) => add(`fx/${key}/${i}`, c, ANCHORS[key] ?? CENTER));

  const { shadows, target, chat_tail: chatTail, ...buttons } = ui;
  shadows.forEach((c, i) => add(variantName('ui/shadow', i), c, CENTER));
  add('ui/target', target, CENTER);
  add('ui/chat_tail', chatTail, { x: 0.5, y: 0 });
  for (const [key, canvas] of Object.entries(buttons)) add(`ui/${key}`, canvas, TOP_LEFT);
  return frames;
}
