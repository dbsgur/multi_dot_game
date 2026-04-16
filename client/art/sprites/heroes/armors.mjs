import { Canvas, sprite } from '../../lib/canvas.mjs';
import { colorIndex } from '../../palette.mjs';
import { COAT, LEGS, ROBE } from '../bodies.mjs';
import { ahead, behind } from './figure.mjs';

// 갑옷. 입으면 옷이 그 갑옷의 모양과 색으로 바뀐다. 몸의 틀은 저고리(`coat`)나 두루마기(`robe`)의 것을 그대로 쓰고
// 색과 무늬와 덧붙이는 것(어깨, 망토, 날개, 빛)만 갑옷마다 다르다. 색은 아이템 아이콘을 따른다.
// 고른 옷 색은 `ACCENT`라고 적은 곳에 남는다: 허리띠와 바지(치마의 아랫단), 깃과 소매 끝, 속옷의 소매. 망토의 안감도 옷 색이다.
//   저고리 틀: sleeve 소매 셋, panel 몸판 셋, collar 깃 둘, belt 허리띠 셋, hem 자락 셋, pants 바지 둘, shoes 신발 둘,
//              skirt 여자의 치마 셋(적지 않으면 몸판의 색을 짙게 쓴다)
//   두루마기 틀: outer 겉 넷, collar 깃과 소매 끝 둘, belt 허리띠 셋, shoes 신발 둘
// 색은 모두 밝은 쪽부터 적는다.

const ACCENT = 'accent';
const GOLD = ['gold3', 'gold2', 'gold1'];

/** 덧붙이는 것이 그려지는 자리. 숫자가 클수록 더 뒤다. */
const AURA = behind(9, true);
const DISC = behind(4);
const CAPE = behind(3);
const WING = behind(2);
const SPARK = behind(1, true);
const ON_BACK = ahead(1);

// ── 어깨 ──────────────────────────────────────────────────────────────
// 화면 왼쪽 어깨의 것이고 오른쪽은 뒤집어 쓴다. [그림, 왼쪽 위의 x, y]. 여자는 어깨가 좁아 한 칸 안으로 들어간다.
const SHOULDERS = {
  small: [['.MM.', 'Mmmn', '.nn.'], 1, 14, 6, 15],
  big: [['.GMM.', 'GMMmn', 'Mmmnn', '.gnn.'], 0, 13, 5, 14],
  spiked: [['.M...', 'MM.M.', 'GMMmn', 'Mmmnn', '.gnn.'], 0, 12, 5, 13],
};

// ── 망토 ──────────────────────────────────────────────────────────────
// 앞에서는 몸 뒤로 안감(l L)과 접힌 가장자리(C c)가 보이고, 뒤에서는 겉(C c D)이 등을 덮는다. t는 아랫단의 테.
const CAPE_FRONT = [
  '...llllllllll...',
  '..llllllllllll..',
  '.CllllllllllllC.',
  '.CllllllllllllC.',
  '.CLllllllllllLC.',
  'CCLllllllllllLCC',
  'CcLlllLllLlllLcC',
  '.tcLLlllllLLLct.',
];
const CAPE_BACK = [
  '....CCccccDD....',
  '....CCccccDD....',
  '...CCCcccDcDD...',
  '...CCcccDccDD...',
  '...CCcccDccDD...',
  '..CCCcccDcccDD..',
  '..CCccccDcccDD..',
  '..CCccDccccDcDD.',
  '..ttttttttttttt.',
];
const CAPE_SIDE = [
  ['.CC...', '.CcD..', '.CcD..', '..cDD.', '..cDD.', '..ccD.', '..ccDD', '.cccDD', '.tttt.'],
  ['.CC...', '.CcD..', '.CcD..', '..cDD.', '..ccD.', '...ccD', '...cDD', '..cccD', '..tttt'],
];

// ── 날개와 띠 ─────────────────────────────────────────────────────────
/** 화면 왼쪽으로 펼친 깃털 날개. 오른쪽은 뒤집어 쓴다. */
const FEATHER_WING = [
  '.ll.....',
  'lwwl....',
  'lwwwl...',
  'lwwwwl..',
  '.lwwwwl.',
  '.ldwwwww',
  '..lwdwww',
  '..ldwdww',
  '...lwdwd',
  '....ldd.',
  '.....d..',
];
/** 어깨에서 위로 굽이쳐 떠오르는 날개옷의 띠. 화면 왼쪽 것이다. */
const RIBBON = [
  ['....bb', '..bbBb', '.bBBb.', 'bBBb..', 'bBb...', 'bBb...', '.bBb..', '..bBb.', '...bBb', '...bBb', '..bBb.', '..bb..'],
  ['...bb.', '.bbBb.', 'bBBb..', 'bBb...', 'bBb...', '.bBb..', '.bBb..', '..bBb.', '...bBb', '...bBb', '..bBb.', '..bb..'],
];

// ── 빛과 불꽃 ─────────────────────────────────────────────────────────
const scatter = (x, y, salt) => {
  let hash = Math.imul(x + 41, 0x27d4eb2d) ^ Math.imul(y + 23, 0x165667b1) ^ Math.imul(salt + 1, 0x9e3779b1);
  hash = Math.imul(hash ^ (hash >>> 15), 0x85ebca6b);
  return (hash ^ (hash >>> 13)) >>> 0;
};

/**
 * 머리와 어깨 뒤로 타오르는 검은 불꽃 22×19. 속은 검고 가장자리만 붉게 달아오른다. 어깨에서 솟아 위로 갈수록 넓어진다.
 * `salt`마다 혀의 모양이 다르다.
 */
function blackFlames(salt) {
  const [width, height] = [22, 19];
  const canvas = new Canvas(width, height);
  const top = Array.from({ length: width }, (_, x) => {
    const lean = (x - 10.5) / 10.5;
    return Math.round(2 + lean * lean * 9 + (scatter(x, 0, salt) % 4) - (x % 3 === salt % 3 ? 2 : 0));
  });
  const burning = (x, y) =>
    x >= 0 && x < width && y < height && y >= Math.max(0, top[x]) && Math.abs(x - 10.5) <= 10.5 - Math.max(0, y - 9) * 0.9;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (!burning(x, y)) continue;
      const depth = y - top[x];
      const rim = !burning(x - 1, y) || !burning(x + 1, y);
      const tip = scatter(x, y, salt) % 3 === 0 ? 'gold2' : 'red3';
      canvas.set(x, y, depth <= 0 ? tip : depth === 1 || rim ? 'red2' : depth === 2 ? 'red1' : 'ink2');
    }
  }
  return canvas;
}

/** 머리 뒤에 뜬 일식. 검은 해를 금빛 테가 두르고 여덟 갈래로 빛살이 뻗는다. */
function eclipseDisc() {
  const size = 23;
  const [disc, glow] = [new Canvas(size, size), new Canvas(size, size)];
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const [dx, dy] = [x - 11, y - 11];
      const far = Math.hypot(dx, dy);
      const onRay = dx === 0 || dy === 0 || Math.abs(dx) === Math.abs(dy);
      if (far <= 6.6) disc.set(x, y, far <= 5.2 ? 'ink' : 'ink2');
      else if (far <= 8.4) disc.set(x, y, far <= 7.5 ? 'gold3' : 'gold2');
      else if (onRay && far <= (dx === 0 || dy === 0 ? 11 : 10)) disc.set(x, y, far <= 9.6 ? 'gold3' : 'gold2');
      else if (far <= 10.4 && (x + y) % 2 === 0) glow.set(x, y, 'goldVeil');
    }
  }
  return { disc, glow };
}

/** 머리 뒤에 번지는 둥근 빛 21×21. */
function nimbus(veil) {
  const canvas = new Canvas(21, 21);
  for (let y = 0; y < 21; y++) {
    for (let x = 0; x < 21; x++) {
      const far = Math.hypot(x - 10, y - 10);
      if (far > 6.5 && (far <= 8.6 || (far <= 10.2 && (x + y) % 2 === 0))) canvas.set(x, y, veil);
    }
  }
  return canvas;
}

const WISP = {
  legend: { x: 'paper3', b: 'blue5', B: 'blue4' },
  frames: [['..b', '.bb', 'bxb', 'bxB', '.BB', '...'], ['...', 'b..', 'bb.', 'bxb', 'Bxb', 'BB.']],
  glow: ['..aaa..', '.aaaaa.', 'aaaaaaa', 'aaaaaaa', 'aaaaaaa', '.aaaaa.', '..aaa..'],
};
const TWINKLE = { big: ['.g.', 'gxg', '.g.'], small: ['...', '.x.', '...'] };
/** 별가루가 반짝이는 자리. 몸 둘레이고, 장신구가 뜨는 머리 위는 비워 둔다. 걸음마다 큰 것과 작은 것이 바뀐다. */
const STARS = [[-6, 1, 0], [18, 11, 0], [19, 2, 1], [-5, 12, 1], [-3, 7, 1], [17, 17, 0], [-4, 18, 1]];

// ── 갑옷들 ────────────────────────────────────────────────────────────
// texture: [바꿀 색, 새 색, (x, y) => 바꿀 칸인지]. 몸판의 무늬다.
// emblem: 앞에서 본 가슴의 점 [x, y, 색]. 몸 그림의 왼쪽 위에서 잰다.
const checker = (x, y) => (x + y) % 2 === 0;
const rows = (x, y) => y % 2 === 1;
const quilt = (x, y) => (x + y * 2) % 4 === 0;

const ARMORS = {
  cotton_robe: {
    cut: 'coat', sleeve: ['paper3', 'paper2', 'paper1'], panel: ['paper3', 'paper2', 'paper1'], collar: ACCENT,
    belt: ['straw3', 'straw2', 'straw1'], hem: ['paper2', 'paper1', 'stone3'], pants: ACCENT, shoes: ['wood2', 'wood1'],
  },
  quilted_robe: {
    cut: 'coat', sleeve: ['jade3', 'jade2', 'jade1'], panel: ['jade3', 'jade2', 'jade1'], collar: ['paper2', 'paper1'],
    belt: ACCENT, hem: ['jade2', 'jade2', 'jade1'], pants: ACCENT, shoes: ['ink3', 'ink2'],
    texture: [['jade2', 'jade1', quilt]],
  },
  leather_armor: {
    cut: 'coat', sleeve: ACCENT, panel: ['wood4', 'wood3', 'wood2'], collar: ['wood2', 'wood1'],
    belt: ['wood1', 'wood1', 'wood0'], hem: ['wood3', 'wood2', 'wood1'], pants: ACCENT, shoes: ['wood1', 'wood0'],
    emblem: [[7, 4, 'stone3'], [8, 4, 'stone2']],
  },
  scale_armor: {
    cut: 'coat', sleeve: ['blue3', 'blue2', 'blue1'], panel: ['blue4', 'blue3', 'blue1'], collar: ['gold2', 'gold1'],
    belt: ACCENT, hem: ['gold2', 'gold1', 'blue1'], pants: ACCENT, shoes: ['ink3', 'ink2'],
    texture: [['blue3', 'blue2', checker]],
    shoulder: ['small', { M: 'blue4', m: 'blue3', n: 'blue1' }],
  },
  fur_armor: {
    cut: 'coat', sleeve: ['blue3', 'blue2', 'blue1'], panel: ['blue3', 'blue2', 'blue1'], collar: ['paper3', 'paper1'],
    belt: ACCENT, hem: ['paper3', 'paper3', 'paper1'], pants: ACCENT, shoes: ['wood2', 'wood1'],
    shoulder: ['small', { M: 'paper3', m: 'paper2', n: 'paper1' }],
  },
  ebony_armor: {
    cut: 'coat', sleeve: ['ink3', 'ink2', 'ink'], panel: ['stone1', 'ink3', 'ink2'], collar: ['red2', 'red1'],
    belt: ACCENT, hem: ['red1', 'red1', 'red0'], pants: ACCENT, shoes: ['ink2', 'ink'],
    shoulder: ['small', { M: 'stone1', m: 'ink3', n: 'ink2' }],
    emblem: [[7, 2, 'gold2'], [8, 2, 'gold1']],
  },
  jade_plate_armor: {
    cut: 'coat', sleeve: ['jade2', 'jade1', 'leaf0'], panel: ['jade3', 'jade2', 'jade1'], collar: ['gold2', 'gold1'],
    belt: ACCENT, hem: ['gold2', 'jade1', 'leaf0'], pants: ACCENT, shoes: ['ink3', 'ink2'],
    texture: [['jade2', 'jade1', rows]],
    shoulder: ['small', { M: 'gold2', m: 'jade2', n: 'jade1' }],
  },
  azure_dragon_armor: {
    cut: 'coat', sleeve: ['blue2', 'blue1', 'blue0'], panel: ['blue4', 'blue2', 'blue1'], collar: ['gold3', 'gold2'],
    belt: ACCENT, hem: ['gold2', 'gold1', 'blue0'], pants: ACCENT, shoes: ['blue1', 'blue0'],
    texture: [['blue2', 'blue1', checker]],
    shoulder: ['big', { G: 'gold3', M: 'gold2', m: 'gold1', n: 'blue1', g: 'gold1' }],
    emblem: [[7, 2, 'red2'], [8, 2, 'red1']],
  },
  chain_armor: {
    cut: 'coat', sleeve: ['stone3', 'stone2', 'stone1'], panel: ['red2', 'red1', 'red0'], collar: ['stone3', 'stone2'],
    belt: ACCENT, hem: ['red1', 'red1', 'red0'], pants: ACCENT, shoes: ['ink3', 'ink2'],
    texture: [['stone2', 'paper3', checker]],
    shoulder: ['small', { M: 'paper3', m: 'stone3', n: 'stone1' }],
    emblem: [[7, 1, 'paper3'], [8, 1, 'paper3'], [7, 2, 'paper3'], [8, 2, 'paper1'], [6, 2, 'paper3'], [9, 2, 'paper1'], [7, 3, 'paper3'], [8, 3, 'paper1']],
  },
  knight_armor: {
    cut: 'coat', sleeve: ['paper3', 'paper1', 'stone2'], panel: ['paper3', 'paper1', 'stone2'], collar: ['gold2', 'gold1'],
    belt: ACCENT, hem: ['blue2', 'blue1', 'blue0'], pants: ACCENT, shoes: ['stone3', 'stone1'],
    shoulder: ['big', { G: 'gold2', M: 'paper3', m: 'paper1', n: 'stone2', g: 'gold1' }],
    cape: { outer: ['blue2', 'blue1', 'blue0'], trim: 'gold2' },
  },
  feather_robe: {
    cut: 'robe', outer: ['paper3', 'paper2', 'blue4', 'blue3'], collar: ACCENT, belt: ['gold2', 'gold1', 'wood2'],
    shoes: ['paper1', 'stone3'],
    ribbon: { b: 'blue5', B: 'blue4' }, nimbus: 'mist',
  },
  golden_lotus_armor: {
    cut: 'coat', sleeve: ['gold3', 'gold2', 'gold1'], panel: ['paper3', 'gold3', 'gold2'], collar: ['rose', 'red2'],
    belt: ACCENT, hem: ['rose', 'red2', 'red1'], skirt: ['rose', 'red2', 'red1'], pants: ACCENT, shoes: ['gold2', 'gold1'],
    shoulder: ['big', { G: 'rose', M: 'gold3', m: 'gold2', n: 'gold1', g: 'red2' }],
    wings: { l: 'paper3', w: 'paper2', d: 'paper1' }, nimbus: 'goldVeil',
  },
  black_flame_armor: {
    cut: 'coat', sleeve: ['ink3', 'ink2', 'ink'], panel: ['stone1', 'ink3', 'ink2'], collar: ['red3', 'red2'],
    belt: ACCENT, hem: ['red3', 'red2', 'red1'], pants: ACCENT, shoes: ['ink2', 'ink'],
    shoulder: ['spiked', { G: 'gold2', M: 'stone1', m: 'ink3', n: 'ink2', g: 'red2' }],
    flames: true, emblem: [[7, 2, 'gold2'], [8, 2, 'red2']],
  },
  underworld_robe: {
    cut: 'robe', outer: ['stone1', 'ink3', 'ink2', 'ink'], collar: ACCENT, belt: ['paper3', 'paper1', 'stone2'], shoes: ['ink2', 'ink'],
    wisps: true, cape: { outer: ['ink3', 'ink2', 'ink'], trim: 'paper1' },
  },
  stardust_cloak: {
    cut: 'robe', outer: ['plum3', 'plum2', 'plum1', 'plum0'], collar: ACCENT, belt: GOLD, shoes: ['blue1', 'blue0'],
    texture: [['plum2', 'paper3', (x, y) => scatter(x, y, 3) % 11 === 0], ['plum1', 'gold3', (x, y) => scatter(x, y, 4) % 13 === 0]],
    shoulder: ['big', { G: 'gold3', M: 'plum3', m: 'plum2', n: 'plum1', g: 'gold2' }],
    cape: { outer: ['blue1', 'blue0', 'plum0'], trim: 'gold3', starry: true, wide: true }, stars: true,
  },
  eclipse_armor: {
    cut: 'coat', sleeve: ['ink3', 'ink2', 'ink'], panel: ['stone1', 'ink3', 'ink2'], collar: ['gold3', 'gold2'],
    belt: ACCENT, hem: ['gold2', 'gold1', 'ink2'], pants: ACCENT, shoes: ['gold2', 'gold1'],
    shoulder: ['big', { G: 'gold3', M: 'gold3', m: 'gold2', n: 'gold1', g: 'gold1' }],
    cape: { outer: ['ink3', 'ink2', 'ink'], trim: 'gold2' }, eclipse: true,
    emblem: [[7, 1, 'gold3'], [8, 1, 'gold2'], [7, 2, 'ink'], [8, 2, 'ink'], [7, 3, 'gold2'], [8, 3, 'gold1']],
  },
};

/** 그림이 있는 갑옷의 key들. `shared/data/items.json`의 갑옷이 모두 여기에 있어야 한다. */
export const ARMOR_KEYS = Object.keys(ARMORS);

const drawAll = (poses, legend) =>
  Object.fromEntries(Object.entries(poses).map(([pose, rows]) => [pose, sprite(rows, legend)]));

function retint(canvas, textures, emblem) {
  for (const [from, to, test] of textures ?? []) {
    const [old, fresh] = [colorIndex(from), colorIndex(to)];
    for (let y = 0; y < canvas.height; y++) {
      for (let x = 0; x < canvas.width; x++) if (canvas.get(x, y) === old && test(x, y)) canvas.set(x, y, fresh);
    }
  }
  for (const [x, y, color] of emblem ?? []) if (canvas.get(x, y)) canvas.set(x, y, color);
  return canvas;
}

/** 덧붙이는 것들 [걸음마다의 그림들, x, y, 자리]. 몸의 왼쪽 끝에서 잰다. */
function extrasOf(spec, cloth, female) {
  const extras = { down: [], up: [], side: [] };
  const add = (facing, frames, x, y, role) => extras[facing].push([frames, x, y, role]);
  if (spec.cape) {
    const { outer, trim, starry, wide } = spec.cape;
    const legend = { C: outer[0], c: outer[1], D: outer[2], l: cloth[1], L: cloth[2], t: trim ?? outer[2] };
    const stars = (canvas, salt) =>
      starry
        ? retint(canvas, [[outer[1], 'paper3', (x, y) => scatter(x, y, salt) % 9 === 0], [outer[0], 'gold3', (x, y) => scatter(x, y, salt + 1) % 7 === 0]])
        : canvas;
    const back = stars(sprite(CAPE_BACK, legend), 5);
    const sides = CAPE_SIDE.map((frame, i) => stars(sprite(frame, legend), 7 + i));
    add('down', [sprite(CAPE_FRONT, legend)], 0, 15, CAPE);
    if (wide) add('down', [sprite(['C', 'C', 'C', 'c'], legend)], -1, 18, CAPE);
    if (wide) add('down', [sprite(['C', 'C', 'C', 'c'], legend)], 16, 18, CAPE);
    add('up', [back], 0, 14);
    add('side', sides, 10, 14, CAPE);
  }
  if (spec.shoulder) {
    const [kind, legend] = spec.shoulder;
    const [shape, x, y, sideX, sideY] = SHOULDERS[kind];
    const left = sprite(shape, legend);
    const inset = female ? 1 : 0;
    for (const facing of ['down', 'up']) {
      add(facing, [left], x + inset, y);
      add(facing, [left.flipX()], 16 - x - inset - left.width, y);
    }
    add('side', [left], sideX + inset, sideY);
  }
  if (spec.wings) {
    const left = sprite(FEATHER_WING, spec.wings);
    const right = left.flipX();
    add('down', [left], -6, 8, WING);
    add('down', [right], 14, 8, WING);
    add('up', [left], -5, 8, ON_BACK);
    add('up', [right], 13, 8, ON_BACK);
    add('side', [right], 10, 7, WING);
  }
  if (spec.ribbon) {
    const left = RIBBON.map((frame) => sprite(frame, spec.ribbon));
    const right = left.map((frame) => frame.flipX());
    for (const facing of ['down', 'up']) {
      add(facing, left, -3, 3, WING);
      add(facing, right, 13, 3, WING);
    }
    add('side', right, 9, 3, WING);
  }
  if (spec.nimbus) for (const facing of ['down', 'up', 'side']) add(facing, [nimbus(spec.nimbus)], -2, -3, AURA);
  if (spec.flames) {
    const frames = [blackFlames(0), blackFlames(1), blackFlames(2)];
    for (const facing of ['down', 'up', 'side']) add(facing, frames, -3, -4, DISC);
  }
  if (spec.wisps) {
    const frames = WISP.frames.map((frame) => sprite(frame, WISP.legend));
    const flipped = [frames[1], frames[0]];
    const glow = [sprite(WISP.glow, { a: 'frostVeil' })];
    for (const facing of ['down', 'up']) {
      add(facing, frames, -5, 6, WING);
      add(facing, flipped, 18, 7, WING);
      add(facing, glow, -7, 6, AURA);
      add(facing, glow, 16, 7, AURA);
    }
    add('side', flipped, 16, 5, WING);
    add('side', glow, 14, 5, AURA);
  }
  if (spec.stars) {
    const twinkle = { g: 'gold3', x: 'paper3' };
    const [big, small] = [sprite(TWINKLE.big, twinkle), sprite(TWINKLE.small, twinkle)];
    for (const facing of ['down', 'up', 'side']) {
      for (const [x, y, late] of STARS) add(facing, late ? [small, big] : [big, small], x, y, SPARK);
    }
  }
  if (spec.eclipse) {
    const { disc, glow } = eclipseDisc();
    for (const facing of ['down', 'up', 'side']) {
      add(facing, [disc], -4, -4, DISC);
      add(facing, [glow], -4, -4, AURA);
    }
  }
  return extras;
}

/**
 * `key` 갑옷을 입은 몸. `tones`는 고른 옷 색(`OUTFIT_COLORS`의 하나), `sex`는 'male'이나 'female', `skin`은 손의 살갗 색이다.
 * `body`와 `legs`는 옷(`outfits.mjs`의 `dress`)과 같은 모양이고, `extras`는 방향마다 덧붙이는 것들이다.
 */
export function wear(key, tones, sex, skin) {
  const spec = ARMORS[key];
  const { cloth } = tones;
  const pick = (slot, count) => (slot === ACCENT ? cloth.slice(count === 2 ? 1 : 0, count === 2 ? 3 : count) : slot);
  const paint = (poses, flat) =>
    Object.fromEntries(
      Object.entries(poses).map(([pose, canvas]) => [pose, retint(canvas, spec.texture, !flat && pose.startsWith('down') ? spec.emblem : null)]),
    );
  const extras = extrasOf(spec, cloth, sex === 'female');
  const shoes = { k: spec.shoes[0], K: spec.shoes[1] };
  if (spec.cut === 'robe') {
    const [outer, collar, belt] = [spec.outer, pick(spec.collar, 2), pick(spec.belt, 3)];
    const legend = {
      ...skin, ...shoes, P: outer[0], p: outer[1], q: outer[2], Q: outer[3], w: collar[0], W: collar[1],
      T: belt[0], t: belt[1], i: belt[2],
    };
    return { body: paint(drawAll(ROBE[sex], legend)), extras };
  }
  const [sleeve, panel, collar] = [pick(spec.sleeve, 3), pick(spec.panel, 3), pick(spec.collar, 2)];
  const [belt, hem, pants] = [pick(spec.belt, 3), pick(spec.hem, 3), pick(spec.pants, 2)];
  const legend = {
    ...skin, ...shoes, A: sleeve[0], a: sleeve[1], q: sleeve[2], B: panel[0], b: panel[1], D: panel[2],
    w: collar[0], W: collar[1], R: belt[0], r: belt[1], d: belt[2], F: hem[0], f: hem[1], V: hem[2], p: pants[0], P: pants[1],
  };
  if (sex !== 'female') return { body: paint(drawAll(COAT[sex], legend)), legs: paint(drawAll(LEGS[sex], legend), true), extras };
  // 여자의 틀은 가슴 아래가 다 치마라서 자락의 색 대신 몸판의 색을 한 단계 짙게 쓴다. 치마의 아랫단은 바지 자리라서 바지의 색이다.
  const skirt = spec.skirt ?? [panel[1], panel[1], panel[2]];
  return {
    body: paint(drawAll(COAT[sex], { ...legend, F: skirt[0], f: skirt[1], V: skirt[2] })),
    legs: paint(drawAll(LEGS[sex], { ...legend, F: pants[0], f: pants[0], V: pants[1] }), true),
    extras,
  };
}
