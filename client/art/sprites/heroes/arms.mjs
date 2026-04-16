import { Canvas } from '../../lib/canvas.mjs';

// 무기의 재료. 단계(1~8)와 등급(일반, 고급)마다 하나이고, 아이템 아이콘과 같은 색을 쓴다.
// 든 자세(`<무기>.mjs`)는 모양을 그대로 두고 여기의 색으로 칠한다.
//   blade 날이나 몸체, 밝은 쪽부터 넷      haft 자루, 밝은 쪽부터 셋
//   trim 코등이와 테, 밝은 쪽부터 셋        wrap 술과 끈과 칼집, 밝은 쪽부터 셋
//   face 방패의 바탕, 밝은 쪽부터 넷        orb 구슬, 어두운 쪽부터 다섯
//   ember 지팡이 끝의 불씨 [속, 안쪽, 바깥, 그늘]    halo 불씨와 구슬을 두른 빛
//   emblem 큰 방패에 새긴 무늬      fx 무기 둘레에 곁들이는 것

const GOLD = ['gold3', 'gold2', 'gold1'];
const RED = ['red3', 'red2', 'red1'];
const WOOD = ['wood3', 'wood2', 'wood1'];

const PLAIN = {
  blade: ['paper3', 'blue4', 'blue3', 'blue2'],
  haft: WOOD,
  trim: GOLD,
  wrap: RED,
  face: ['red3', 'red2', 'red1', 'red0'],
  orb: ['blue3', 'blue4', 'blue5', 'blue5', 'paper3'],
  ember: ['paper3', 'gold3', 'gold2', 'gold1'],
  grip: ['paper2', 'ink3'],
  string: 'paper1',
  gem: 'red2',
  halo: null,
  emblem: 'hammer',
  fx: null,
};

const MATERIALS = {
  // 셋째 단계까지의 쇠붙이: 언월도, 카타나, 쌍칼, 두 방패.
  wood: {
    blade: ['wood5', 'wood5', 'wood4', 'wood3'], trim: ['wood3', 'wood2', 'wood1'], wrap: ['straw3', 'straw2', 'straw1'],
    face: ['wood4', 'wood3', 'wood2', 'wood1'], grip: ['wood3', 'wood1'], emblem: 'stud',
  },
  iron: {
    blade: ['stone3', 'stone3', 'stone2', 'stone1'], trim: ['stone2', 'stone1', 'ink3'], wrap: ['stone3', 'stone2', 'stone1'],
    face: ['stone2', 'stone1', 'ink3', 'ink2'], grip: ['stone3', 'ink3'], emblem: 'stud',
  },
  bronze: {
    blade: ['gold3', 'gold2', 'gold1', 'wood2'], haft: ['jade2', 'jade1', 'leaf0'], trim: ['wood4', 'wood2', 'wood1'],
    wrap: ['jade3', 'jade2', 'jade1'], face: ['jade3', 'jade2', 'jade1', 'leaf0'], emblem: 'face',
  },
  steel: { emblem: 'face' },
  frost: {
    blade: ['paper3', 'blue5', 'blue4', 'blue3'], haft: ['blue3', 'blue2', 'blue1'], trim: ['blue5', 'blue4', 'blue2'],
    wrap: ['blue5', 'blue4', 'blue3'], face: ['blue4', 'blue3', 'blue2', 'blue1'],
    orb: ['blue1', 'blue2', 'blue3', 'blue4', 'paper3'], ember: ['paper3', 'blue5', 'blue4', 'blue3'],
    string: 'blue5', halo: 'frostVeil', emblem: 'horned', fx: 'shard',
  },
  storm: {
    blade: ['gold3', 'plum3', 'plum2', 'plum1'], haft: ['stone1', 'ink3', 'ink2'], wrap: ['plum3', 'plum2', 'plum1'],
    face: ['plum2', 'plum1', 'plum0', 'ink'], orb: ['ink', 'ink2', 'ink3', 'stone1', 'stone2'],
    ember: ['paper3', 'gold3', 'plum3', 'plum2'], string: 'gold3', halo: 'plumVeil', emblem: 'horned', fx: 'bolt',
  },
  // 셋째 단계까지의 나무: 지팡이, 활, 염주.
  willow: {
    blade: ['wood5', 'wood4', 'wood3', 'wood2'], haft: ['wood4', 'wood3', 'wood2'], trim: ['leaf5', 'leaf4', 'leaf3'],
    wrap: ['leaf4', 'leaf3', 'leaf2'], ember: ['paper3', 'leaf5', 'leaf4', 'leaf3'],
  },
  bamboo: {
    blade: ['leaf5', 'leaf5', 'leaf4', 'leaf2'], haft: ['leaf5', 'leaf4', 'leaf2'], trim: ['leaf5', 'leaf3', 'leaf1'],
    wrap: ['leaf3', 'leaf2', 'leaf1'], ember: ['paper3', 'leaf5', 'leaf4', 'leaf2'], string: 'paper2',
  },
  birch: {
    blade: ['paper3', 'paper2', 'wood5', 'wood3'], haft: ['paper2', 'wood5', 'wood3'], trim: RED,
    ember: ['paper3', 'red3', 'red2', 'red1'],
  },
  persimmon: { blade: ['stone3', 'stone2', 'stone1', 'ink3'], haft: ['stone2', 'stone1', 'ink3'], ember: ['gold3', 'red3', 'red2', 'red1'] },
  // 셋째 단계까지의 구슬.
  glass: { trim: WOOD },
  crystal: { orb: ['plum1', 'plum2', 'plum3', 'rose', 'paper3'], trim: ['stone3', 'stone2', 'ink3'] },
  jadeite: { orb: ['leaf0', 'jade1', 'jade2', 'jade2', 'jade3'], trim: ['gold2', 'gold1', 'wood1'], halo: 'jadeVeil' },
  amber: { orb: ['red1', 'gold1', 'gold1', 'gold2', 'gold3'], trim: ['gold3', 'gold2', 'red1'], halo: 'goldVeil' },
  // 넷째 단계부터는 무기의 종류와 상관없이 같은 재료다.
  jade: {
    blade: ['paper3', 'jade3', 'jade2', 'jade1'], haft: ['wood2', 'wood1', 'wood0'], face: ['jade3', 'jade2', 'jade1', 'leaf0'],
    orb: ['leaf0', 'jade1', 'jade2', 'jade3', 'paper3'], ember: ['paper3', 'jade3', 'jade2', 'jade1'],
    string: 'paper2', gem: 'gold2', halo: 'jadeVeil', emblem: 'ring',
  },
  dragon: {
    blade: ['paper3', 'blue4', 'blue2', 'blue1'], haft: ['blue2', 'blue1', 'blue0'], face: ['blue3', 'blue2', 'blue1', 'blue0'],
    orb: ['blue0', 'blue1', 'blue2', 'blue3', 'blue4'], ember: ['paper3', 'blue4', 'blue3', 'blue2'],
    string: 'gold3', halo: 'frostVeil', emblem: 'horned',
  },
  silver: {
    blade: ['paper3', 'paper3', 'stone3', 'stone1'], haft: ['red1', 'red0', 'wood0'], trim: ['paper3', 'stone3', 'stone2'],
    wrap: ['red2', 'red1', 'red0'], face: ['red2', 'red1', 'red0', 'wood0'], orb: ['blue2', 'blue3', 'blue4', 'blue5', 'paper3'],
    ember: ['paper3', 'blue5', 'blue4', 'blue3'], gem: 'red1', halo: 'mist', emblem: 'cross',
  },
  griffin: {
    blade: ['paper3', 'paper1', 'stone2', 'stone1'], haft: ['blue2', 'blue1', 'blue0'], wrap: ['paper3', 'paper1', 'stone3'],
    face: ['gold3', 'gold2', 'gold1', 'wood2'], orb: ['blue0', 'blue1', 'blue2', 'blue3', 'blue4'], gem: 'blue2', emblem: 'wings',
  },
  feather: {
    blade: ['paper3', 'paper3', 'paper2', 'paper1'], haft: ['gold2', 'gold1', 'wood2'], wrap: ['blue5', 'blue4', 'blue3'],
    face: ['paper3', 'blue4', 'blue3', 'blue2'], orb: ['stone3', 'paper1', 'blue5', 'paper3', 'paper3'],
    ember: ['paper3', 'paper3', 'blue5', 'blue4'], string: 'gold3', gem: 'blue4', halo: 'mist', emblem: 'wings', fx: 'plume',
  },
  lotus: {
    blade: ['paper3', 'gold3', 'gold2', 'gold1'], haft: ['wood3', 'wood2', 'wood1'], wrap: ['rose', 'red2', 'red1'],
    face: ['jade2', 'jade1', 'leaf0', 'leaf0'], orb: ['red2', 'gold1', 'gold2', 'gold3', 'paper3'],
    ember: ['paper3', 'rose', 'red2', 'red1'], string: 'gold3', gem: 'rose', halo: 'goldVeil', emblem: 'lotus', fx: 'petal',
  },
  flame: {
    blade: ['stone1', 'ink3', 'ink2', 'ink'], haft: ['ink3', 'ink2', 'ink'], trim: ['gold2', 'gold1', 'red1'],
    face: ['ink3', 'ink2', 'ink', 'ink'], orb: ['ink', 'ink2', 'ink3', 'red2', 'gold2'], ember: ['gold3', 'red3', 'red2', 'red1'],
    grip: ['red2', 'ink2'], string: 'red3', gem: 'red3', halo: 'emberVeil', emblem: 'flame', fx: 'flame',
  },
  nether: {
    blade: ['paper3', 'stone1', 'ink3', 'ink2'], haft: ['ink3', 'ink2', 'ink'], trim: ['paper3', 'paper1', 'stone2'],
    face: ['stone1', 'ink3', 'ink2', 'ink'], orb: ['ink2', 'ink3', 'stone1', 'blue4', 'blue5'],
    ember: ['paper3', 'blue5', 'blue4', 'blue3'], string: 'blue5', gem: 'blue4', halo: 'frostVeil', emblem: 'skull', fx: 'wisp',
  },
  stardust: {
    blade: ['paper3', 'plum3', 'plum2', 'plum1'], haft: ['blue2', 'blue1', 'blue0'], trim: ['gold3', 'paper3', 'plum3'],
    wrap: ['plum3', 'plum2', 'plum1'], face: ['blue1', 'blue0', 'plum0', 'ink'], orb: ['plum1', 'plum2', 'plum3', 'plum3', 'paper3'],
    ember: ['paper3', 'gold3', 'plum3', 'plum2'], string: 'paper3', gem: 'gold3', halo: 'plumVeil', emblem: 'star', fx: 'star',
  },
  eclipse: {
    blade: ['gold3', 'ink3', 'ink2', 'ink'], haft: ['ink3', 'ink2', 'ink'], wrap: GOLD, face: ['ink3', 'ink2', 'ink', 'ink'],
    orb: ['ink', 'ink', 'ink2', 'ink3', 'gold3'], ember: ['ink', 'ink2', 'gold3', 'gold2'],
    grip: ['gold2', 'ink2'], string: 'gold3', gem: 'gold3', halo: 'goldVeil', emblem: 'eclipse', fx: 'corona',
  },
};

/** 셋째 단계까지는 무기의 갈래마다 재료가 다르다. 차례는 1단계 일반, 1단계 고급, 2단계 일반, … */
const EARLY = {
  metal: ['wood', 'iron', 'bronze', 'steel', 'frost', 'storm'],
  timber: ['willow', 'bamboo', 'birch', 'persimmon', 'frost', 'storm'],
  glass: ['glass', 'crystal', 'jadeite', 'amber', 'frost', 'storm'],
};
const LATE = ['jade', 'dragon', 'silver', 'griffin', 'feather', 'lotus', 'flame', 'nether', 'stardust', 'eclipse'];
const FAMILY = {
  glaive: 'metal', katana: 'metal', twin_blades: 'metal', great_shield: 'metal', sword_shield: 'metal',
  staff: 'timber', bow: 'timber', beads: 'timber', orb: 'glass',
};
/** 단계마다 있는 등급의 수. 일반과 고급이다. */
const GRADES = 2;

// 무기 둘레에 곁들이는 것. 몸보다 뒤에 그려 무기가 몸 밖으로 나온 곳에서만 보인다.
//   veil 둘레에 번지는 빛      rim 외곽선 바로 밖을 두르는 테      dots 흩뿌리는 점의 색과 수
//   lick 위로 타오르는 불길의 색(아래부터)      twinkle 십자로 반짝이는 별의 색 [가운데, 팔]과 수
const EFFECTS = {
  shard: { twinkle: [['paper3', 'blue4'], 2] },
  bolt: { twinkle: [['gold3', 'gold2'], 2] },
  plume: { veil: 'mist', dots: [['paper3'], 3] },
  petal: { veil: 'goldVeil', dots: [['rose', 'paper3'], 4] },
  flame: { veil: 'emberVeil', lick: ['red2', 'red3', 'gold2'] },
  wisp: { veil: 'frostVeil', dots: [['blue5', 'blue4'], 4], twinkle: [['paper3', 'blue4'], 1] },
  star: { veil: 'plumVeil', dots: [['paper3', 'gold3'], 5], twinkle: [['paper3', 'gold3'], 2] },
  corona: { veil: 'goldVeil', rim: ['gold2', 'gold3'], twinkle: [['paper3', 'gold3'], 1] },
};
/** 빛이 그림 밖으로 번지는 폭. */
const MARGIN = 4;
const FAR = 99;

/** 칸마다 다른, 그러나 언제나 같은 수. 무기 그림 안의 자리로 정하므로 걸음마다 빛이 무기를 따라간다. */
const scatter = (x, y, salt) => {
  let hash = Math.imul(x + 31, 0x27d4eb2d) ^ Math.imul(y + 17, 0x165667b1) ^ Math.imul(salt + 1, 0x9e3779b1);
  hash = Math.imul(hash ^ (hash >>> 15), 0x85ebca6b);
  return (hash ^ (hash >>> 13)) >>> 0;
};

/** 무기 그림 하나의 둘레에 곁들일 빛. 그림보다 사방으로 `MARGIN`만큼 넓다. */
function drawGlow(source, { veil, rim, dots, lick, twinkle }) {
  const [width, height] = [source.width + MARGIN * 2, source.height + MARGIN * 2];
  const far = new Uint8Array(width * height).fill(FAR);
  for (let y = 0; y < source.height; y++) {
    for (let x = 0; x < source.width; x++) {
      if (source.pixels[y * source.width + x]) far[(y + MARGIN) * width + x + MARGIN] = 0;
    }
  }
  // 그림에서 상하좌우로 몇 칸 떨어졌는지. 앞에서 한 번, 뒤에서 한 번 훑으면 된다.
  for (let y = 0, at = 0; y < height; y++) {
    for (let x = 0; x < width; x++, at++) {
      if (x > 0 && far[at - 1] + 1 < far[at]) far[at] = far[at - 1] + 1;
      if (y > 0 && far[at - width] + 1 < far[at]) far[at] = far[at - width] + 1;
    }
  }
  for (let y = height - 1, at = width * height - 1; y >= 0; y--) {
    for (let x = width - 1; x >= 0; x--, at--) {
      if (x < width - 1 && far[at + 1] + 1 < far[at]) far[at] = far[at + 1] + 1;
      if (y < height - 1 && far[at + width] + 1 < far[at]) far[at] = far[at + width] + 1;
    }
  }
  const canvas = new Canvas(width, height);
  const distance = (x, y) => (x < 0 || y < 0 || x >= width || y >= height ? FAR : far[y * width + x]);
  // 한 칸 떨어진 곳은 외곽선이 덮으므로 두 칸째부터 칠한다.
  const dab = (x, y, color) => {
    if (distance(x, y) >= 2 && distance(x, y) < FAR) canvas.set(x, y, color);
  };
  const cells = [];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const d = far[y * width + x];
      if (veil && (d === 2 || (d === 3 && (x + y) % 2 === 0))) canvas.set(x, y, veil);
      if (rim && d === 2) canvas.set(x, y, rim[scatter(x, y, 0) % 4 === 0 ? 1 : 0]);
      if (d === 3) cells.push([scatter(x, y, 1), x, y]);
    }
  }
  if (lick) {
    for (let x = 0; x < width; x++) {
      for (let y = 2; y < height - 2; y++) {
        // 그림의 윗가장자리에서만 불길이 오른다.
        if (far[y * width + x] !== 2 || far[(y + 2) * width + x] !== 0) continue;
        const roll = scatter(x, y, 2) % 8;
        if (roll < 2) continue;
        dab(x, y, lick[0]);
        if (roll >= 4) dab(x, y - 1, lick[1]);
        if (roll >= 7) dab(x, y - 2, lick[2]);
      }
    }
  }
  // 세 칸 떨어진 곳 가운데 서로 먼 자리를 고른다.
  cells.sort((a, b) => a[0] - b[0]);
  const taken = [];
  const spots = (count, apart) => {
    const picked = [];
    for (const [, x, y] of cells) {
      if (picked.length >= count) break;
      if (taken.some(([tx, ty]) => Math.abs(tx - x) + Math.abs(ty - y) < apart)) continue;
      taken.push([x, y]);
      picked.push([x, y]);
    }
    return picked;
  };
  if (twinkle) {
    const [[center, arm], count] = twinkle;
    for (const [x, y] of spots(count, 7)) {
      for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) dab(x + dx, y + dy, arm);
      canvas.set(x, y, center);
    }
  }
  if (dots) {
    const [colors, count] = dots;
    spots(count, 4).forEach(([x, y], i) => canvas.set(x, y, colors[i % colors.length]));
  }
  return { canvas, margin: MARGIN };
}

const made = new Map();

/**
 * `kind` 무기의 `tier`단계 `grade`등급의 재료. `kind`는 weapons.json의 key, `tier`는 1부터, `grade`는 0이 일반, 1이 고급이다.
 * 돌려주는 것의 `armed`는 `figure.mjs`의 것과 같되, 재료에 빛이 있으면 그 빛도 함께 그린다.
 */
export function armsOf(kind, tier, grade) {
  const name = `${kind}/${tier}/${grade}`;
  if (made.has(name)) return made.get(name);
  const step = (tier - 1) * GRADES + grade;
  const material = step < EARLY.metal.length ? EARLY[FAMILY[kind]]?.[step] : LATE[step - EARLY.metal.length];
  if (!material || grade < 0 || grade >= GRADES) throw new Error(`재료가 없는 무기: ${name}`);
  const tones = { ...PLAIN, ...MATERIALS[material] };
  const effect = EFFECTS[tones.fx];
  const glows = new WeakMap();
  const glow = (canvas) => {
    if (!glows.has(canvas)) glows.set(canvas, drawGlow(canvas, effect));
    return glows.get(canvas);
  };
  const arms = {
    ...tones,
    material,
    tier,
    grade,
    armed: (...parts) => ({ parts, outlined: true, weapon: true, glow: effect ? glow : undefined }),
  };
  made.set(name, arms);
  return arms;
}

/** 재료마다 한 번만 그려 두는 무기 그림들. `make(arms)`가 그 재료로 칠한 그림을 돌려준다. */
export function forged(make) {
  const kept = new Map();
  return (arms) => {
    if (!kept.has(arms)) kept.set(arms, make(arms));
    return kept.get(arms);
  };
}
