import { Canvas, sprite } from '../../lib/canvas.mjs';

const SIZE = 16;
/** 지붕 꼭대기에 얹는 띠. 아래쪽은 비어 지붕이 비친다. */
const ridge = (rows, legend) => new Canvas(SIZE, SIZE).map(rows, legend);
const four = (rows) => rows.map((row) => row.repeat(SIZE / row.length));

// ── 동양 기와집 ─────────────────────────────────────────

const GIWA = {
  h: 'stone2', m: 'stone1', d: 'ink3', k: 'ink2', K: 'ink', T: 'paper1', t: 'stone3', s: 'stone2', S: 'stone1',
  j: 'jade2', J: 'jade3', i: 'jade1', o: 'red2', y: 'gold2', R: 'red2', r: 'red1', D: 'red0',
  p: 'paper1', P: 'paper2', w: 'wood1', W: 'wood2', g: 'gold2', G: 'gold3', f: 'stone3', F: 'paper1',
};
/** 수키와 골이 세로로 이어진 검은 기와. */
const GIWA_ROOF = four(['hmkd', 'mmkk', 'mdkd', 'mdkk', 'mmkk', 'mdkd', 'ddkk', 'KKkd', 'hmkk', 'mmkd', 'mdkk', 'mdkk', 'mmkd', 'mdkk', 'ddkd', 'KKkk']);
const GIWA_EAVES = [
  ...four(['mdkd', 'KKkk', 'tTtk', 'TKtk', 'sSsK']),
  'KKKKKKKKKKKKKKKK',
  'jJjojijijJjojiji',
  'iiiiiiiiiiiiiiii',
];
const giwaHouse = {
  roof: sprite(GIWA_ROOF, GIWA),
  ridge: ridge(
    ['KKKKKKKKKKKKKKKK', 'ttTtttTtttTtttTt', 'PPPPPPPPPPPPPPPP', 'pppppppppppppppp', 'mmdmmmdmmmdmmmdm', 'KKKKKKKKKKKKKKKK', 'k.kkk.kkk.kkk.kk'],
    GIWA,
  ),
  front: sprite(
    [
      ...GIWA_EAVES,
      'Rrpppppppppppppp',
      'RrPPwwwwwwwwwPPP',
      'RrPPwGwGwGwgwPPP',
      'RrPPwwwwwwwwwPPP',
      'RrPPwGwgwgwgwPPP',
      'RrppwwwwwwwwwppP',
      'FfffFfffFfffFfff',
      'sSSKsSSKsSSKsSSK',
    ],
    GIWA,
  ),
  door: sprite(
    [
      ...GIWA_EAVES,
      'RwwwwwwwwwwwwwwD',
      'RwGwGwGwwGwGwgwD',
      'RwGwGwgwwGwGwgwD',
      'RwwwwwwwwwwwwwwD',
      'RwGwgwgwwGwgwgwD',
      'RwWWWWWyyWWWWWwD',
      'KFFFFFffffffffSK',
      'KSSSSSSSSSSSSSSK',
    ],
    GIWA,
  ),
};

// ── 서양 박공집 ─────────────────────────────────────────

const GABLE = {
  L: 'red3', l: 'red2', r: 'red1', d: 'red0', K: 'ink2', w: 'wood1', W: 'wood2', b: 'wood0', p: 'paper1', P: 'paper2',
  g: 'gold2', G: 'gold3', y: 'gold1', c: 'wood3', C: 'wood4', f: 'stone3', F: 'paper1', s: 'stone2', S: 'stone1', e: 'leaf3', E: 'leaf2', v: 'rose',
};
/** 물고기 비늘처럼 겹친 붉은 기와. */
const GABLE_ROOF = [
  ...four(['lLlrrrrd', 'lllrrrrd', 'rlrdrrdd', 'drddlLlr', 'rrrdlllr', 'rrrdrlrd', 'rrddddrd', 'lLlrrrdd']),
  ...four(['lllrrrrd', 'lllrrrrd', 'rlrdrrdd', 'drddlLlr', 'rrrdlllr', 'rrrdllrd', 'rrddrrdd', 'ddrdddrd']),
];
const GABLE_EAVES = ['lLlrrrrdlLlrrrrd', 'lllrrrrdlllrrrrd', 'rlrdrrddrlrdrrdd', 'LLLLLLLLLLLLLLLL', 'rrrrrrrrrrrrrrrr', 'KKKKKKKKKKKKKKKK'];
const gableHouse = {
  roof: sprite(GABLE_ROOF, GABLE),
  ridge: ridge(['KKKKKKKKKKKKKKKK', 'LLLlLLLlLLLlLLLl', 'LllrLllrLllrLllr', 'lrrdlrrdlrrdlrrd', 'KKKKKKKKKKKKKKKK', 'd.ddd.ddd.ddd.dd'], GABLE),
  front: sprite(
    [
      ...GABLE_EAVES,
      'WwwwwwwwwwwwwwwW',
      'WwPpwwwwwwwwpPpW',
      'WwPwbGGbGGbewPPW',
      'WwwPbGgbgGbePwPW',
      'WwPPbbbbbbbbPPwW',
      'WwPPbGgbgybePPPW',
      'WwPvEveEvEevEPPW',
      'WwwwwwwwwwwwwwwW',
      'FffsFfffsFffsfff',
      'sSSKsSSSKsSSKsSS',
    ],
    GABLE,
  ),
  door: sprite(
    [
      'lLlrrrrLLlLrrrrd',
      'lllrrrLPPlLlrrrd',
      'rlrdrLPPPPlLrrdd',
      'LLLLLPPbbPPlLLLL',
      'rrrLPPbGgbPPlLrr',
      'KKLPPPPbbPPPPlLK',
      'KLwwwwwwwwwwwwlK',
      'LlwbbbbbbbbbbwKl',
      'WwbcCcbcCcbcCbwW',
      'WwbcccbcccbccbwW',
      'WwbSScbcccbSSbwW',
      'WwbcccbcccgccbwW',
      'WwbcccbcccgccbwW',
      'WwbSScbcccbSSbwW',
      'sKFFFFffffffffKs',
      'KsSSSSSSSSSSSSSK',
    ],
    GABLE,
  ),
};

// ── 천국과 극락의 흰 신전 ──────────────────────────────────

const TEMPLE = {
  p: 'paper3', P: 'paper2', q: 'paper1', s: 'stone3', S: 'stone2', a: 'blue5', b: 'blue4', B: 'blue3', c: 'blue2', C: 'blue1',
  G: 'gold3', g: 'gold2', y: 'gold1', w: 'wood2',
};
/** 깃털처럼 둥글게 겹친 하늘빛 돌기와. 위 줄이 아래 줄을 덮는다. */
function feathered() {
  const canvas = new Canvas(SIZE, SIZE, 'blue3');
  for (let row = 5; row >= -1; row--) {
    for (let i = -1; i <= 2; i++) {
      const [cx, cy] = [i * 8 + (row & 1) * 4 + 3.5, row * 4 - 1.5];
      for (let y = Math.floor(cy); y <= cy + 5; y++) {
        for (let x = Math.floor(cx - 4); x <= cx + 4; x++) {
          const r = Math.hypot(x - cx, y - cy);
          if (r > 4.4) continue;
          canvas.set(x, y, r > 3.6 ? (x < cx - 1 ? 'blue4' : 'blue3') : x < cx - 1 ? 'blue5' : 'blue4');
        }
      }
    }
  }
  return canvas;
}
const TEMPLE_EAVES = ['BbbbBbbbBbbbBbbb', 'GGGGGGGGGGGGGGGG', 'gyggyggygygyggyg', 'pppppppppppppppp', 'qPPqPPqPPqPPqPPq', 'SSSSSSSSSSSSSSSS'];
const whiteTemple = {
  roof: feathered(),
  ridge: ridge(['wwwwwwwwwwwwwwww', 'gGgyygGggGgyygGg', 'GppGgGppGppGgGpp', 'yggyyyggyggyyygg', 'pppppppppppppppp', 'BBBBBBBBBBBBBBBB'], TEMPLE),
  front: sprite(
    [
      ...TEMPLE_EAVES,
      'GggyCCCCGggyCCCC',
      'pPqsCcccpPqsCccc',
      'pPqsCcBcpPqsCcBc',
      'pPqsCcccpPqsCccc',
      'pPqsCcBcpPqsCcBc',
      'pPqsCcccpPqsCccc',
      'pPqsCcBcpPqsCcBc',
      'GggyCcccGggyCccc',
      'pppppppppppppppp',
      'qqqqsqqqqqqqsqqq',
    ],
    TEMPLE,
  ),
  door: sprite(
    [
      'BbbbBbbGGybbBbbb',
      'GGGGGGGppgyGGGGG',
      'gyggyGpPPPgyyggy',
      'ppppGpPGgPPgyppp',
      'qPPGpPGggyPPgyPq',
      'SSGgggggggggggyS',
      'GggywwwwwwwwGggy',
      'pPqswGGygGGypPqs',
      'pPqswGgygGgypPqs',
      'pPqswGgygGgypPqs',
      'pPqswGpygpgypPqs',
      'pPqswGgygGgypPqs',
      'pPqswGgygGgypPqs',
      'GggywgyygygyGggy',
      'pppppppppppppppp',
      'sqqqqqqqqqqqqqqs',
    ],
    TEMPLE,
  ),
};

// ── 두 지옥의 검은 사당 ───────────────────────────────────

const SHRINE = {
  K: 'ink', k: 'ink2', d: 'ink3', m: 'stone1', h: 'stone2', D: 'red0', r: 'red1', R: 'red2', e: 'red3', g: 'gold2', G: 'gold3', p: 'plum0', P: 'plum1',
};
/** 끝이 뾰족한 검은 돌기와. */
const SHRINE_ROOF = [
  ...four(['dkkkkkkk', 'mdkkkkdk', 'KmdkkdkK', 'KKmddkKK', 'kkKmkKkk', 'kdkKKmdk', 'dkKKKKmd', 'kKkkkkKm']),
  ...four(['dkkppkkk', 'mdkkkkdk', 'KmdkkdkK', 'KKmddkKK', 'kkKmkKkk', 'kdkKKmdk', 'dkKKKKmd', 'kKkkkkKm']),
];
const SHRINE_EAVES = ['dkkkkkkkdkkkkkkk', 'mdkkkkdkmdkkkkdk', 'KmdkkdkKKmdkkdkK', 'hmmmmmmmhmmmmmmm', 'RrrDRrrDRrrDRrrD', 'KKKKKKKKKKKKKKKK'];
const darkShrine = {
  roof: sprite(SHRINE_ROOF, SHRINE),
  ridge: ridge(['K..Ke..KK..Ke..K', 'mKKeRKKmmKKeRKKm', 'hmmRrmmhhmmRrmmh', 'dddDDddddddDDddd', 'KKKKKKKKKKKKKKKK', 'k.kkkk.kk.kkkk.k'], SHRINE),
  front: sprite(
    [
      ...SHRINE_EAVES,
      'mdkkkkkkkkkkkkkk',
      'mdkKKKKKKKKKKKkk',
      'mdkKeKeKgKeKeKkk',
      'mdkKRKgKgKgKRKkk',
      'mdkKRKeKgKeKRKkk',
      'mdkKrKRKeKRKrKkk',
      'mdkKKKKKKKKKKKkk',
      'mdkkkkkkkkkkkkkk',
      'hmmmhmmmmhmmmhmm',
      'dkkKdkkkKdkkKdkk',
    ],
    SHRINE,
  ),
  door: sprite(
    [
      'dkkkkkkKKkkkkkkk',
      'mdkkkkKhhKkkkkdk',
      'KmdkkKhRrmKkkdkK',
      'hmmmKhReerdKmmmm',
      'RrrKhmRrrrmdKrrD',
      'KKKhmmmmmmmddKKK',
      'mdRrKKKKKKKKRrkk',
      'mdRrKpDrrDpKRrkk',
      'mGgRKDrRRrDKGgRk',
      'mgeRKrRegRrKgeRk',
      'mdRrKrRgGRrKRrkk',
      'mdRrKDrRRrDKRrkk',
      'mdRrKpDrrDpKRrkk',
      'mdRrKKppppKKRrkk',
      'KhhhhmmmmmmmmmmK',
      'KdddddddddddddkK',
    ],
    SHRINE,
  ),
};

// ── 서양 성벽 ──────────────────────────────────────────

const ASHLAR = { h: 'paper2', d: 'stone2', D: 'stone1' };
/** 네모반듯하게 다듬은 돌을 쌓은 성벽. 줄눈이 모든 변형에서 같다. */
function ashlar(tones, paint) {
  const canvas = new Canvas(SIZE, SIZE, 'ink2');
  [[0, 0, 7, 7], [8, 0, 7, 7], [4, 8, 7, 7], [12, 8, 7, 7]].forEach(([left, top, w, h], i) => {
    const [face, light, dark] = tones[i] ? ['stone2', 'stone3', 'stone1'] : ['stone3', 'paper1', 'stone2'];
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const color = y === 0 || x === 0 ? light : y === h - 1 || x === w - 1 ? dark : face;
        canvas.set((left + x) % SIZE, top + y, color);
      }
    }
  });
  return paint(canvas);
}
const castleWall = [
  ashlar([0, 0, 0, 0], (c) => c.map(['h..', '.h.'], ASHLAR, 9, 1).map(['dd'], ASHLAR, 6, 12)),
  ashlar([1, 0, 0, 0], (c) => c.map(['..D', '.D.', '.DD', 'D..'], ASHLAR, 10, 2)),
  ashlar([0, 0, 1, 0], (c) => c.map(['dd.', '..d'], ASHLAR, 2, 3).map(['h'], ASHLAR, 13, 9)),
];

/** 직사각형으로 깔린 집을 지붕, 용마름, 앞면, 문으로 나눠 그린다. 성벽은 여느 담처럼 한 칸짜리 변형들이다. */
export const buildings = {
  giwa_house: giwaHouse,
  gable_house: gableHouse,
  white_temple: whiteTemple,
  dark_shrine: darkShrine,
  castle_wall: castleWall,
};
