import { boss } from './boss.mjs';
import { effects } from './fx.mjs';
import { consumables, itemIcon } from './items.mjs';
import { monsters } from './monsters.mjs';
import { deadPlayer, players } from './players.mjs';
import { props } from './props.mjs';
import { skillIcons } from './skills.mjs';
import { tiles } from './tiles.mjs';
import { ui } from './ui.mjs';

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

  for (const [job, { attack, ...walks }] of Object.entries(players)) {
    for (const [facing, list] of Object.entries(walks)) list.forEach((c, i) => add(`player/${job}/${facing}/${i}`, c, FEET));
    for (const [facing, canvas] of Object.entries(attack)) add(`player/${job}/attack/${facing}`, canvas, FEET);
  }
  add('player/dead', deadPlayer, FEET);

  for (const [key, list] of Object.entries(monsters)) list.forEach((c, i) => add(`monster/${key}/${i}`, c, FEET));
  for (const [key, list] of Object.entries(boss)) list.forEach((c, i) => add(`boss/${key}/${i}`, c, FEET));

  for (const { key, grade } of items) {
    const icon = itemIcon(key, grade);
    if (icon) add(`item/${key}`, icon, TOP_LEFT);
  }
  for (const [key, canvas] of Object.entries(consumables)) add(`item/${key}`, canvas, TOP_LEFT);
  for (const [key, canvas] of Object.entries(skillIcons)) add(`skill/${key}`, canvas, TOP_LEFT);

  for (const [key, list] of Object.entries(effects)) {
    list.forEach((c, i) => add(`fx/${key}/${i}`, c, key === 'levelup' ? FEET : CENTER));
  }

  add('ui/shadow', ui.shadow, CENTER);
  add('ui/target', ui.target, CENTER);
  add('ui/chat_tail', ui.chat_tail, { x: 0.5, y: 0 });
  return frames;
}
