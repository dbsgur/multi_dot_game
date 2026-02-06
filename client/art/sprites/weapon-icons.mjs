import { Canvas, sprite } from '../lib/canvas.mjs';
import { lambert, tone } from '../lib/shading.mjs';
import { staffs } from './staff-icons.mjs';

/**
 * 무기 아이콘 54개. 무기마다 모양 하나를 그리고 재료로 색을, 단계로 장식을 바꾼다.
 * 재료 색: 날 l w d, 자루 h H, 코등이 g G, 술 t, 방패 바탕 f F.
 */
const METAL = {
  wood: { l: 'wood5', w: 'wood4', d: 'wood3', h: 'wood1', H: 'wood2', g: 'wood1', G: 'wood2', t: 'straw3', f: 'wood3', F: 'wood2' },
  iron: { l: 'stone3', w: 'stone2', d: 'stone1', h: 'wood1', H: 'wood2', g: 'ink3', G: 'stone1', t: 'stone3', f: 'ink3', F: 'ink2' },
  bronze: { l: 'gold2', w: 'gold1', d: 'wood2', h: 'jade1', H: 'jade2', g: 'wood1', G: 'wood2', t: 'jade3', f: 'jade2', F: 'jade1' },
  steel: { l: 'paper3', w: 'blue4', d: 'blue2', h: 'red1', H: 'red2', g: 'gold1', G: 'gold2', t: 'red2', f: 'red2', F: 'red1' },
  frost: { l: 'paper3', w: 'blue5', d: 'blue3', h: 'blue1', H: 'blue2', g: 'blue2', G: 'blue4', t: 'blue4', f: 'blue3', F: 'blue2' },
  storm: { l: 'gold3', w: 'plum2', d: 'plum1', h: 'ink3', H: 'stone1', g: 'gold1', G: 'gold2', t: 'plum3', f: 'plum1', F: 'plum0' },
};
const TIMBER = {
  willow: { l: 'wood4', w: 'wood3', d: 'wood2', g: 'leaf3', G: 'leaf4', r: 'wood1', s: 'paper1', t: 'leaf4' },
  bamboo: { l: 'leaf5', w: 'leaf4', d: 'leaf2', g: 'leaf1', G: 'leaf5', r: 'leaf1', s: 'paper2', t: 'leaf5' },
  birch: { l: 'paper2', w: 'wood5', d: 'wood3', g: 'red1', G: 'red2', r: 'red2', s: 'paper1', t: 'red2' },
  persimmon: { l: 'stone2', w: 'stone1', d: 'ink3', g: 'gold1', G: 'gold2', r: 'red2', s: 'paper1', t: 'red3' },
  frost: { l: 'paper3', w: 'blue4', d: 'blue3', g: 'blue2', G: 'paper3', r: 'blue1', s: 'blue5', t: 'blue4' },
  storm: { l: 'plum3', w: 'plum2', d: 'plum1', g: 'gold2', G: 'gold3', r: 'gold2', s: 'gold3', t: 'gold3' },
};
/** 구슬 색은 어두운 쪽부터. 끝의 g G는 받침. */
const GLASS = {
  glass: { ramp: ['blue3', 'blue4', 'blue5', 'blue5', 'paper3'], g: 'wood1', G: 'wood3' },
  crystal: { ramp: ['plum1', 'plum2', 'plum3', 'rose', 'paper3'], g: 'ink3', G: 'stone2' },
  jade: { ramp: ['leaf0', 'jade1', 'jade2', 'jade2', 'jade3'], g: 'wood1', G: 'gold1' },
  amber: { ramp: ['red1', 'gold1', 'gold1', 'gold2', 'gold3'], g: 'red1', G: 'gold2' },
  frost: { ramp: ['blue1', 'blue2', 'blue3', 'blue4', 'paper3'], g: 'blue1', G: 'blue4' },
  storm: { ramp: ['ink', 'ink2', 'ink3', 'stone1', 'stone2'], g: 'plum1', G: 'plum3' },
};

const SHARD = sprite(['.x.', 'xXx', '.x.'], { x: 'blue4', X: 'paper3' });
const BOLT = sprite(['..Y', '.Y.', 'YYY', '.y.', 'y..'], { Y: 'gold3', y: 'gold2' });

const GLAIVE = [
  '................',
  '.............l..',
  '...........dwl..',
  '..........dwwl..',
  '.........dwwwl..',
  '.....d..dwwwl...',
  '......ddwwwwl...',
  '......dwwwll....',
  '.....GgGl.......',
  '.....hHg........',
  '....hH.t........',
  '...hH..tt.......',
  '..hH....t.......',
  '.hH.............',
  '.h..............',
  '................',
];
const KATANA = [
  '................',
  '..............l.',
  '.............lw.',
  '............lwd.',
  '...........lwd..',
  '..........lwd...',
  '.........lwd....',
  '.......llwd.....',
  '......lwwd......',
  '..g..lwwd.......',
  '..Gglwwd........',
  '...Ggdd.........',
  '..hxGg..........',
  '.hxh.g..........',
  '.xh.............',
  '................',
];
const TWIN = [
  '................',
  '.l............l.',
  '.lw..........wl.',
  '.dwl........lwd.',
  '..dwl......lwd..',
  '...dwl....lwd...',
  '....dwl..lwd....',
  '.....dwllwd.....',
  '......dwwd......',
  '.g...lwddwl...g.',
  '.Gg.lwd..dwl.gG.',
  '..gGwd....dwGg..',
  '...gG......Gg...',
  '..hh.g....g.hh..',
  '.tH..........Ht.',
  '................',
];
const TOWER = [
  '................',
  '...llllllllll...',
  '..lwwwwwwwwwwd..',
  '..lwffffffffwd..',
  '..lwffffffffwd..',
  '..lwffffffffwd..',
  '..lwffffffffwd..',
  '..lwffffffffwd..',
  '..lwffffffffwd..',
  '..lwffffffffwd..',
  '..lwffffffffwd..',
  '..lwffffffffwd..',
  '..lwFFFFFFFFwd..',
  '..lwwwwwwwwwdd..',
  '...dddddddddd...',
  '................',
];
/** 단계가 오를수록 널빤지 → 치우 얼굴 → 뿔 달린 치우 얼굴. */
const TOWER_FACE = {
  1: ['...F..F...', '.GF..F.G..', '...F..F...', '...FGGF...', '..FGllGF..', '..FGlwGF..', '...FGGF...', '...F..F...', '.GF..F.G..'],
  2: ['..........', '.GG....GG.', '..GG..GG..', '..xk..kx..', '....GG....', '...GGGG...', '.x......x.', '.xx.xx.xx.', '..x.xx.x..'],
  3: ['GG......GG', '.GGG..GGG.', '..xk..kx..', '....GG....', '.G.GGGG.G.', '.x......x.', '.xxxxxxxx.', '.x.xxxx.x.', '....xx....'],
};
const SWORD = [
  '................',
  '.............ll.',
  '............lwd.',
  '...........lwd..',
  '..........lwd...',
  '.........lwd....',
  '........lwd.....',
  '.......lwd......',
  '......lwd.......',
  '.....lwd........',
  '.g..lwd.........',
  '..gGwd..........',
  '...gG...........',
  '..hhgg..........',
  '.hH..g..........',
  '................',
];
const ROUND = [
  '..llll..',
  '.lffffd.',
  'lfFwwFfd',
  'lfwGGwfd',
  'lfwGgwfd',
  'lfFwwFfd',
  '.dffffd.',
  '..dddd..',
];

const drawGlaive = (colors, tier, material) => {
  const canvas = sprite(GLAIVE, colors);
  if (tier === 1) canvas.rect(7, 10, 2, 3, 0);
  if (tier === 3) canvas.set(4, 4, colors.w).set(5, 4, colors.d).set(4, 5, colors.d).set(14, 1, colors.l);
  return canvas;
};
const drawKatana = (colors, tier, material) => {
  const canvas = sprite(KATANA, { ...colors, x: tier === 1 ? colors.H : 'paper2' });
  if (tier > 1) canvas.set(3, 14, colors.t).set(4, 14, colors.t);
  return canvas;
};
const drawTwin = (colors, tier, material) => {
  const canvas = sprite(TWIN, tier === 1 ? { ...colors, t: colors.h } : colors);
  if (tier > 1) canvas.set(7, 8, 'gold3').set(8, 8, 'gold2');
  return canvas;
};
const drawTower = (colors, tier, material) => {
  const canvas = sprite(TOWER, colors).map(TOWER_FACE[tier], { ...colors, G: tier === 1 ? colors.l : 'gold2', x: 'paper3', k: 'ink' }, 3, 3);
  if (tier === 3) canvas.set(2, 1, colors.l).set(13, 1, colors.l).set(1, 0, colors.l).set(14, 0, colors.l);
  return canvas;
};
const drawSwordShield = (colors, tier, material) => {
  const canvas = sprite(SWORD, colors);
  const shield = new Canvas(10, 10).blit(sprite(ROUND, colors), 1, 1).outline('ink');
  if (tier === 1) shield.rect(4, 3, 2, 4, colors.w);
  if (tier === 3) for (const [x, y] of [[2, 2], [7, 2], [2, 7], [7, 7]]) shield.set(x, y, colors.G);
  return canvas.blit(shield, 6, 6);
};

const BOW_CORE = [[2, 1], [3, 1], [4, 2], [5, 2], [6, 2], [7, 3], [8, 3], [9, 4], [10, 5]];
const BOW_BACK = [[4, 1], [5, 1], [6, 1], [7, 2], [8, 2], [9, 3], [10, 4]];
const drawBow = (colors, tier, material) => {
  const canvas = new Canvas(16, 16).line(3, 3, 12, 12, colors.s);
  const both = (x, y, color, shade) => canvas.set(x, y, color).set(15 - y, 15 - x, shade);
  for (const [x, y] of BOW_CORE) both(x, y, colors.w, colors.w);
  for (const [x, y] of BOW_BACK) both(x, y, colors.l, colors.d);
  canvas.set(1, 1, colors.G).set(2, 2, colors.G).set(14, 14, colors.G).set(13, 13, colors.G);
  for (const [x, y] of [[9, 4], [10, 5], [11, 6], [10, 4], [11, 5]]) canvas.set(x, y, colors.r);
  if (material === 'bamboo') for (const [x, y] of [[6, 2], [6, 1], [13, 9], [14, 9]]) canvas.set(x, y, colors.g);
  if (material === 'willow') canvas.set(7, 1, 'leaf4').set(8, 1, 'leaf3').set(14, 7, 'leaf4');
  if (tier > 1) {
    canvas.line(4, 11, 11, 4, 'wood4').set(12, 3, 'blue4').set(13, 2, 'paper3').set(12, 2, 'blue4').set(13, 3, 'blue4');
    canvas.set(3, 11, 'red2').set(4, 12, 'red2').set(3, 12, 'red3').set(2, 12, 'red2').set(3, 13, 'red2');
  }
  return canvas;
};

const STAND = {
  1: ['..gGGGGGGg..', '.gGgggggGGg.', '..gggggggg..'],
  2: ['gG........Gg', 'gGG..GG..GGg', '.gGGGGGGGGg.', '...gggggg...'],
  3: ['gG........Gg', '.gGG....GGg.', '..ggGGGGgg..', '.....gg.....'],
};
const drawOrb = ({ ramp, g, G }, tier, material) => {
  const canvas = new Canvas(16, 16);
  const [cx, cy, r] = [7.5, 6.5, 5.6];
  for (let y = 0; y < 14; y++) {
    for (let x = 0; x < 16; x++) {
      const [nx, ny] = [(x - cx) / r, (y - cy) / r];
      if (nx * nx + ny * ny > 1) continue;
      canvas.set(x, y, tone(ramp, 0.42 + lambert(nx, ny) * 0.5));
    }
  }
  canvas.set(5, 4, 'paper3').set(6, 3, 'paper3').set(5, 3, 'paper3');
  if (material === 'crystal') canvas.line(7, 2, 5, 7, 'paper3').line(5, 7, 9, 11, 'plum3').line(7, 2, 11, 6, 'plum3').line(11, 6, 9, 11, 'plum1');
  if (material === 'jade') canvas.line(4, 8, 7, 7, 'jade3').line(7, 7, 11, 9, 'jade3').line(6, 10, 9, 10, 'jade1');
  if (material === 'amber') canvas.set(8, 7, 'red0').set(9, 7, 'red0').set(8, 8, 'red0').set(10, 6, 'red1').set(7, 9, 'red1');
  if (material === 'frost') canvas.line(7, 3, 7, 10, 'blue5').line(4, 5, 10, 8, 'blue5').line(10, 5, 4, 8, 'blue5');
  if (material === 'storm') canvas.line(9, 3, 6, 7, 'gold3').line(6, 7, 9, 7, 'gold3').line(9, 7, 6, 11, 'gold2');
  canvas.map(STAND[tier], { g, G }, 2, tier === 1 ? 12 : 11);
  return canvas;
};

const drawBeads = (colors, tier) => {
  const canvas = new Canvas(16, 16);
  const bead = sprite(['lw.', 'lwd', '.dd'], colors);
  const count = 9;
  for (let i = 1; i < count; i++) {
    const angle = Math.PI / 2 + (i / count) * Math.PI * 2;
    canvas.blit(bead, Math.round(6.4 + Math.cos(angle) * 5.2), Math.round(5.2 + Math.sin(angle) * 4.6));
  }
  canvas.blit(sprite(['.lw.', 'lwwd', 'wwwd', '.dd.'], colors), 5, 9);
  if (tier > 1) canvas.rect(6, 10, 2, 2, colors.G);
  const tassel = tier === 1 ? [[6, 13], [7, 13], [7, 14]] : [[6, 13], [7, 13], [5, 14], [6, 14], [7, 14], [8, 14]];
  for (const [x, y] of tassel) canvas.set(x, y, y === 13 ? colors.g : colors.t);
  return canvas;
};

const METALS = ['wood', 'iron', 'bronze', 'steel', 'frost', 'storm'].map((name) => [name, METAL[name]]);
const TIMBERS = ['willow', 'bamboo', 'birch', 'persimmon', 'frost', 'storm'].map((name) => [name, TIMBER[name]]);
const GLASSES = ['glass', 'crystal', 'jade', 'amber', 'frost', 'storm'].map((name) => [name, GLASS[name]]);
const STEPS = ['1a', '1b', '2a', '2b', '3a', '3b'];

/** 3단계 재료는 색만으로는 약해서 외곽선 밖에 서릿발과 번개를 곁들인다. 무기마다 빈 자리. */
const SPARE = {
  glaive: [4, 1], katana: [3, 1], twin_blades: [6, 0], great_shield: [12, 9], sword_shield: [2, 2], bow: [1, 6], orb: [13, 1], beads: [6, 4],
};

const series = (weapon, materials, draw) =>
  materials.map(([material, colors], i) => {
    const step = STEPS[i];
    const icon = new Canvas(16, 16).blit(draw(colors, Number(step[0]), material)).outline(step[1] === 'b' ? 'jade2' : 'ink');
    if (SPARE[weapon] && material === 'frost') icon.blit(SHARD, ...SPARE[weapon]);
    if (SPARE[weapon] && material === 'storm') icon.blit(BOLT, ...SPARE[weapon]);
    return [`${weapon}_${step}`, icon];
  });

/** 외곽선까지 두른 완성 아이콘. 일반(a)은 먹, 고급(b)은 옥빛이다. */
export const weaponIcons = Object.fromEntries([
  ...series('glaive', METALS, drawGlaive),
  ...series('katana', METALS, drawKatana),
  ...series('twin_blades', METALS, drawTwin),
  ...series('great_shield', METALS, drawTower),
  ...series('sword_shield', METALS, drawSwordShield),
  ...series('staff', TIMBERS, (_, __, material) => staffs[`${material}_staff`]),
  ...series('bow', TIMBERS, drawBow),
  ...series('orb', GLASSES, drawOrb),
  ...series('beads', TIMBERS, drawBeads),
]);
