import { Canvas, sprite } from '../../lib/canvas.mjs';
import { ahead, behind } from './figure.mjs';

// 장신구. 낮은 단계의 것은 가슴의 목걸이나 허리의 노리개로 한두 점만 보이고,
// 여섯째 단계부터는 머리 위에 떠서 빛난다. 머리 위는 갑옷과 무기가 쓰지 않는 자리라 겹치지 않는다.
//   pendant 가슴 한가운데에 거는 것      charm 허리띠에 차는 것      collar 목에 두르는 것
//   hover 머리 위에 뜨는 것 [걸음마다의 그림들], glow 그 뒤에 번지는 빛의 색
// 색은 아이템 아이콘을 따른다.

const AURA = behind(9, true);
const HOVER = ahead(5);

/** 머리 위에 뜬 것의 아랫줄이 놓이는 높이. 쓰개의 꼭대기보다 위다. */
const HOVER_BOTTOM = -2;

const TRINKETS = {
  acorn_necklace: { pendant: [['wW', 'nn'], { w: 'wood4', W: 'wood3', n: 'wood2' }] },
  firefly_ring: { pendant: [['jx'], { j: 'jade3', x: 'gold3' }] },
  lantern_charm: { charm: [['gG', 'rr', '.r'], { g: 'gold2', G: 'gold3', r: 'red2' }] },
  cairn_talisman: { charm: [['pp', 'pr', 'pp'], { p: 'wood5', r: 'red2' }] },
  imugi_scale: { pendant: [['sS', 'Sg'], { s: 'stone3', S: 'stone2', g: 'gold2' }] },
  wish_orb: { pendant: [['xp', 'pP'], { x: 'paper3', p: 'plum3', P: 'plum2' }] },
  haetae_bell: { charm: [['.r', 'GG', 'Gg'], { r: 'red2', G: 'gold3', g: 'gold2' }] },
  vermilion_feather: { charm: [['R.', 'Rr', 'rR', '.y'], { R: 'red3', r: 'red2', y: 'gold2' }] },
  unicorn_horn: { pendant: [['xp', 'x.', 'p.'], { x: 'paper3', p: 'plum3' }] },
  hydra_fang: { pendant: [['x..x', '.xx.'], { x: 'paper3' }, -1] },
  angel_feather: {
    hover: [[['...xx', '..xxl', '.xxl.', 'gxl..', 'g....'], ['....x', '..xxx', '.xxll', 'gxl..', 'g....']], { x: 'paper3', l: 'paper2', g: 'gold2' }],
    glow: 'mist',
  },
  lotus_lamp: {
    hover: [[['..y..', '.yYy.', 'rRyRr', '.rRr.', '..g..'], ['..y..', '..Y..', 'rRyRr', '.rRr.', '..g..']], { y: 'gold3', Y: 'paper3', R: 'rose', r: 'red2', g: 'jade2' }],
    glow: 'goldVeil',
  },
  cerberus_collar: {
    collar: [['oGrRGo'], { o: 'gold1', G: 'gold2', r: 'red2', R: 'red3' }],
    hover: [
      [['.....r.....', '.r..rYr..r.', 'rYr.rYr.rYr', '.r...r...r.'], ['.r.......r.', 'rYr..r..rYr', '.r..rYr..r.', '.....r.....']],
      { r: 'red2', Y: 'gold3' },
    ],
    glow: 'emberVeil',
  },
  fox_bead: {
    hover: [
      [['r..bb..r', 'R.bxBb.R', '..bBBd..', '...dd...'], ['...bb...', 'r.bxBb.r', 'R.bBBd.R', '...dd...']],
      { r: 'red2', R: 'red3', x: 'paper3', b: 'blue5', B: 'blue4', d: 'blue3' },
    ],
    glow: 'frostVeil',
  },
  eclipse_ring: {
    hover: [[['..GGGGG..', '.GnnnnnG.', 'GnnnnnnnG', '.gnnnnng.', '..ggggg..']], { G: 'gold3', g: 'gold2', n: 'ink' }],
    glow: 'goldVeil',
  },
  rlyeh_tablet: {
    hover: [
      [
        ['.....lss.....', '.....ljsd....', '.l...lsjd..l.', 'ljd..ljsd.ljd', '.sd...sd..sd.'],
        ['.....lss.....', '.l...ljsd..l.', 'ljd..lsjd.ljd', '.sd..ljsd..sd', '......sd.....'],
      ],
      { l: 'leaf4', s: 'leaf2', d: 'leaf1', j: 'jade3' },
    ],
    glow: 'jadeVeil',
  },
};

/** 그림이 있는 장신구의 key들. `shared/data/items.json`의 장신구가 모두 여기에 있어야 한다. */
export const TRINKET_KEYS = Object.keys(TRINKETS);

/** 그림의 둘레로 번지는 빛. 외곽선 바로 밖의 한 칸이고, 그림보다 사방으로 두 칸 넓다. */
function glowAround(frame, veil) {
  const glow = new Canvas(frame.width + 4, frame.height + 4);
  for (let y = 0; y < glow.height; y++) {
    for (let x = 0; x < glow.width; x++) {
      let near = false;
      for (let dy = -2; dy <= 2 && !near; dy++) {
        for (let dx = -2; dx <= 2 && !near; dx++) near = Math.abs(dx) + Math.abs(dy) <= 2 && frame.get(x - 2 + dx, y - 2 + dy) !== 0;
      }
      if (near) glow.set(x, y, veil);
    }
  }
  return glow;
}

const made = new Map();

/**
 * `key` 장신구를 찬 모습. 방향마다 덧붙이는 것들 [걸음마다의 그림들, x, y, 자리]이고, 몸의 왼쪽 끝에서 잰다.
 * 등을 보일 때는 가슴의 목걸이와 허리의 노리개가 보이지 않는다.
 */
export function trinketOf(key) {
  if (made.has(key)) return made.get(key);
  const { pendant, charm, collar, hover, glow } = TRINKETS[key];
  const extras = { down: [], up: [], side: [] };
  if (pendant) {
    const [rows, legend, shift = 0] = pendant;
    const drawn = [sprite(rows, legend)];
    extras.down.push([drawn, 7 + shift, 16]);
    extras.side.push([[sprite(rows.map((row) => row.slice(0, 1)), legend)], 4, 16]);
  }
  if (charm) {
    const drawn = [sprite(...charm)];
    extras.down.push([drawn, 4, 19]);
    extras.side.push([drawn, 6, 19]);
  }
  if (collar) {
    const [rows, legend] = collar;
    extras.down.push([[sprite(rows, legend)], 5, 14]);
    extras.up.push([[sprite(rows.map((row) => row.replace(/[rR]/g, 'G')), legend)], 5, 14]);
    extras.side.push([[sprite(rows.map((row) => row.slice(0, 4)), legend)], 5, 14]);
  }
  if (hover) {
    const [rows, legend] = hover;
    const frames = rows.map((frame) => sprite(frame, legend));
    const [width, height] = [frames[0].width, frames[0].height];
    const x = Math.round(8 - width / 2);
    const y = HOVER_BOTTOM - height + 1;
    const light = glow ? frames.map((frame) => glowAround(frame, glow)) : null;
    for (const facing of ['down', 'up', 'side']) {
      extras[facing].push([frames, x, y, HOVER]);
      if (light) extras[facing].push([light, x - 2, y - 2, AURA]);
    }
  }
  made.set(key, extras);
  return extras;
}
