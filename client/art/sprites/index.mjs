import { beasts as novice } from './beasts/novice.mjs';
import { boss } from './boss.mjs';
import { effects } from './fx.mjs';
import { gearIcons } from './gear/index.mjs';
import { deadPlayer } from './heroes/dead.mjs';
import { heroes } from './heroes/index.mjs';
import { consumables, itemIcon } from './items.mjs';
import { monsters } from './monsters.mjs';
import { props } from './props.mjs';
import { GROUNDED, skillEffects } from './skill-fx.mjs';
import { statusIcons } from './status.mjs';
import { tiles } from './tiles.mjs';
import { ui } from './ui.mjs';
import { ANCHORS, ultimateEffects } from './ultimate-fx.mjs';
import { ultimateIcons } from './ultimate-icons.mjs';
import { weaponIcons } from './weapon-icons.mjs';
import { weaponSkillIcons } from './weapon-skills.mjs';

const TOP_LEFT = { x: 0, y: 0 };
const CENTER = { x: 0.5, y: 0.5 };
const FEET = { x: 0.5, y: 1 };

const variantName = (base, i) => (i === 0 ? base : `${base}#${i}`);

/** 이름 → { canvas, anchor }. 이름은 브라우저 코드와의 약속이다. */
export function collectFrames(items) {
  const frames = new Map();
  const add = (name, canvas, anchor) => {
    if (frames.has(name)) throw new Error(`duplicate frame "${name}"`);
    frames.set(name, { canvas, anchor });
  };

  for (const [key, list] of Object.entries(tiles)) list.forEach((c, i) => add(variantName(`tile/${key}`, i), c, TOP_LEFT));
  for (const [key, list] of Object.entries(props)) list.forEach((c, i) => add(variantName(`prop/${key}`, i), c, FEET));

  add('player/dead', deadPlayer, FEET);
  for (const [weapon, { attack, ...walks }] of Object.entries(heroes)) {
    for (const [facing, list] of Object.entries(walks)) list.forEach((c, i) => add(`player/${weapon}/${facing}/${i}`, c, FEET));
    for (const [facing, { canvas, anchor }] of Object.entries(attack)) add(`player/${weapon}/attack/${facing}`, canvas, anchor);
  }

  for (const [key, list] of Object.entries({ ...monsters, ...novice })) list.forEach((c, i) => add(`monster/${key}/${i}`, c, FEET));
  for (const [key, list] of Object.entries(boss)) list.forEach((c, i) => add(`boss/${key}/${i}`, c, FEET));

  for (const { key, grade } of items) {
    const icon = itemIcon(key, grade);
    if (icon) add(`item/${key}`, icon, TOP_LEFT);
  }
  for (const [key, canvas] of Object.entries({ ...weaponIcons, ...gearIcons })) add(`item/${key}`, canvas, TOP_LEFT);
  for (const [key, canvas] of Object.entries(consumables)) add(`item/${key}`, canvas, TOP_LEFT);
  for (const [key, canvas] of Object.entries({ ...weaponSkillIcons, ...ultimateIcons })) add(`skill/${key}`, canvas, TOP_LEFT);
  for (const [key, canvas] of Object.entries(statusIcons)) add(`status/${key}`, canvas, TOP_LEFT);

  for (const [key, list] of Object.entries({ ...effects, ...skillEffects })) {
    list.forEach((c, i) => add(`fx/${key}/${i}`, c, key === 'levelup' || GROUNDED.has(key) ? FEET : CENTER));
  }
  for (const [key, list] of Object.entries(ultimateEffects)) list.forEach((c, i) => add(`fx/${key}/${i}`, c, ANCHORS[key] ?? CENTER));

  const { shadow, target, chat_tail: chatTail, ...buttons } = ui;
  add('ui/shadow', shadow, CENTER);
  add('ui/target', target, CENTER);
  add('ui/chat_tail', chatTail, { x: 0.5, y: 0 });
  for (const [key, canvas] of Object.entries(buttons)) add(`ui/${key}`, canvas, TOP_LEFT);
  return frames;
}
