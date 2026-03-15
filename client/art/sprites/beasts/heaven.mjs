import { Canvas, sprite } from '../../lib/canvas.mjs';
import { lambert, tone } from '../../lib/shading.mjs';

// 천국과 극락의 사람과 새. 밝은 바닥 위에 서므로 옷과 날개가 희어도 먹선으로 덩어리를 가른다.

/** 층마다 먹선을 두르고 겹친다. 흰 날개 앞의 흰 투구처럼 색이 비슷한 것끼리도 갈라 보인다. */
function layered(width, height, ...layers) {
  const canvas = new Canvas(width, height);
  for (const parts of layers) {
    const sheet = new Canvas(width, height);
    for (const [part, dx, dy] of parts) sheet.blit(part, dx, dy);
    canvas.blit(sheet.outline('ink'));
  }
  return canvas;
}

const ANGEL = {
  h: 'wood2', H: 'wood3', k: 'wood1',
  g: 'gold2', G: 'gold3', o: 'gold1', K: 'wood1', e: 'ink',
  L: 'skin3', s: 'skin2', S: 'skin1', c: 'rose',
  B: 'blue5', b: 'blue4', d: 'blue3', D: 'blue2',
  W: 'paper3', w: 'paper2', p: 'paper1', P: 'stone3',
};
const angel = (rows) => sprite(rows, ANGEL);

/** 머리 위의 빛 고리. 속은 뚫어 뒤가 비친다. */
const halo = layered(12, 5, [[angel(['..GGGGGg..', 'GG......go', '..ggggoo..']), 1, 1]]);
for (let x = 3; x <= 8; x++) halo.set(x, 2, 0);

const herald = angel([
  '...HHHhh.',
  '.HHHhhhhk',
  '.HhhhhhhK',
  '.GGGGGghk',
  '.GeGGegok',
  '.geggeook',
  '.LLLLLsSk',
  '.LccLLsSk',
  '..LLssSk.',
  '...LsS...',
]);
const heraldRobe = [
  angel([
    '......WwwWd.......',
    '....BBbbbbbdD.....',
    '....BBbbbbbddD....',
    '....BBbbbbbddD....',
    '.....gGGGGggo.....',
    '.....BBbbbbdD.....',
    '....BBBbbbbdD.....',
    '....BBbBbbbddD....',
    '...BBBbBbbdbdD....',
    '...BBbbBbbdbddD...',
    '..BBBbBBbbdbbdD...',
    '..BBbbBBbbbdbddD..',
    '..gGGgGGGgggogoo..',
    '.....Ls..sS.......',
  ]),
  angel([
    '......WwwWd.......',
    '....BBbbbbbdD.....',
    '....BBbbbbbddD....',
    '.....gGGGGggo.....',
    '.....BBbbbbdD.....',
    '....BBBbbbbdD.....',
    '....BBbBbbbddD....',
    '....BBbBbbbbddD...',
    '....BBbbBbbdbdD...',
    '...BBBbbBbbbdbdD..',
    '...BBbbbBBbbdbddD.',
    '...BBbbbbBbbbdbdD.',
    '...gGGggGGGgggooo.',
    '......Ls..sS......',
  ]),
];
const heraldArm = angel([
  'Ls.........',
  'sSWb.......',
  '.WBBbb.....',
  '.WBBBbbbd..',
  '..WBBbbdd..',
  '...WWbbd...',
  '.....WW....',
]);
const trumpet = angel([
  'Gg........',
  'GGg.......',
  'KogG......',
  'KKogG.....',
  'KKoogGGGGG',
  'KKoggggggo',
  'KKogo.....',
  'Kogo......',
  'ogo.......',
  'oo........',
]);
const smallWing = [
  angel([
    '.......WW',
    '......WWW',
    '.....WWWw',
    '....WWWwp',
    '...WWWwp.',
    '..WWWwpWW',
    '.WWWwpWWw',
    '.WWwpWWwp',
    'WWwwWWwp.',
    'WwwpWwpWw',
    'WwwpwwwwP',
    'wwpwwwpP.',
    '.wwwwpwP.',
    '.pwwpwP..',
    '..pwPP...',
    '...PP....',
  ]),
  angel([
    '......WWW',
    '....WWWWW',
    '..WWWWWww',
    '.WWWWwwp.',
    'WWWWwppWw',
    'WWWwpWWww',
    'WWwwpWwwP',
    'WwwwpwwP.',
    'WwwpwwpWw',
    'wwwpwwwwP',
    'wwpwwwpP.',
    '.wwwwpwP.',
    '.pwwpwP..',
    '..ppPP...',
  ]),
];

const trumpetAngel = [0, 1].map((n) =>
  layered(
    24, 30,
    [[smallWing[n], 14, 6 + n * 3]],
    [[heraldRobe[n], 5, 15]],
    [[herald, 9, 5 + n]],
    [[trumpet, 1, 8 + n]],
    [[heraldArm, 5, 14 + n]],
  ).blit(halo, 9, n),
);

const GUARD = {
  ...ANGEL,
  a: 'blue3', A: 'blue2', D: 'blue1',
  t: 'wood3', i: 'blue5', I: 'blue4', j: 'blue3',
};
const guard = (rows) => sprite(rows, GUARD);
const bigWing = [
  guard([
    '.........W',
    '........WW',
    '.......WWW',
    '.......WWw',
    '......WWWp',
    '......WWw.',
    '.....WWWp.',
    '.....WWwp.',
    '....WWwpWW',
    '..WWWWwpWw',
    '.WWWWwpWWp',
    'WWWWwpWWw.',
    'WWWwpWWwp.',
    'WWwwpWwp..',
    'WWwpWWwpWW',
    'WwwpWwpWWp',
    'WwpWWwpWw.',
    'wwpWwpWwp.',
    'wwpwwpwp..',
    '.wpwwpwwP.',
    '.wwpwwwP..',
    '..pwwwP...',
    '...PPP....',
  ]),
  guard([
    '........WW',
    '......WWWW',
    '.....WWWWw',
    '.....WWWww',
    '....WWWwwp',
    '....WWWwp.',
    '...WWWwpWW',
    '..WWWwwpWW',
    '.WWWWwpWWw',
    'WWWWwwpWwp',
    'WWWWwpWWp.',
    'WWWwpWWwp.',
    'WWwwpWwpWW',
    'WWwpWWwpWw',
    'WwwpWwpWwp',
    'WwpWWwpWp.',
    'wwpWwpwwp.',
    'wwpwwpwwwP',
    '.wpwwpwwP.',
    '.wwpwwwP..',
    '..pwwwP...',
    '...PPP....',
  ]),
];
const helmet = guard([
  '...aaAA...',
  '.aaAAAAA..',
  '.aggooDAA.',
  '..WWWwwoAD',
  '.WWWwwwpAD',
  'WWWwwwwpD.',
  'gGGGGGGggo',
  '.sesseSgwP',
  '.LeLLesgwP',
  '.LLLLLsgwP',
  '..LLSSsgp.',
  '...sss.p..',
]);
const guardBody = [
  guard([
    '..WwwwwggGo.',
    '.WWwwwwpgGgo',
    '.WwwwwwppgoP',
    '..wwwwwppPLs',
    '..wwwwppPPsS',
    '..gGGGGggoos',
    '..aAAaAADA..',
    '.aaAAaAADAD.',
    '.aAAaaAADAD.',
    '.gGGgGGGggo.',
    '..Lss..sS...',
    '..WWw..wp...',
    '..Gggg.goo..',
    '.WWWw.wwwp..',
  ]),
  guard([
    '..WwwwwggGo.',
    '.WWwwwwpgGgo',
    '.WwwwwwppgoP',
    '..wwwwwppPLs',
    '..wwwwppPPsS',
    '..gGGGGggoos',
    '..aAAaAADA..',
    '.aaAAaAADADD',
    '.gGGgGGGgggo',
    '...LssssS...',
    '...WWwwwp...',
    '..WWWgwwp...',
    '......Ggo...',
  ]),
];
const shield = guard([
  '...GGGg...',
  '..GWWwgg..',
  '.GWaaaapg.',
  'GWaaGgAApo',
  'GWaGWGgApo',
  'GwaGGggApo',
  'gwaAggAApo',
  '.gwAAAApo.',
  '..gopppo..',
  '...oooo...',
]);
const spear = guard([
  '.i.',
  'iiI',
  'iiI',
  'iiI',
  'iiI',
  'iIj',
  'iIj',
  '.g.',
  'GGo',
  ...Array(19).fill('.t.'),
]);
const spearHand = guard(['...Wwww', 'LLsWwww', 'sSs.www']);

const guardianAngel = [0, 1].map((n) =>
  layered(
    24, 30,
    [[bigWing[n], 13, 1 + n]],
    [[guardBody[n], 5, 15 + n]],
    [[spear, 1, 1]],
    [[spearHand, 1, 14 + n]],
    [[helmet, 6, 2 + n]],
    [[shield, 4, 15 + n]],
  ),
);

const HUB = { x: 15.5, y: 14 };
/** 두 테를 금빛의 깊이로도 가른다. 마주 본 쪽이 짙고, 엇갈려 끼운 쪽이 옅다. */
const GOLDS = [
  ['wood1', 'wood3', 'gold1', 'gold1', 'gold2', 'gold3'],
  ['gold1', 'gold1', 'gold2', 'gold3', 'gold3', 'paper3'],
];
/** 테 하나: 반지름, 굵기, 눕힌 각, 갸우뚱한 각. */
const WHEELS = [
  [{ reach: 9.8, tube: 1, lean: 0, roll: 0 }, { reach: 13, tube: 1, lean: 1.14, roll: -0.36 }],
  [{ reach: 9.8, tube: 1, lean: 0, roll: 0 }, { reach: 13, tube: 1, lean: 1.14, roll: 0.36 }],
];

function onRim({ lean, roll }, [x, y, z]) {
  const [y1, z1] = [y * Math.cos(lean) - z * Math.sin(lean), y * Math.sin(lean) + z * Math.cos(lean)];
  return [x * Math.cos(roll) - y1 * Math.sin(roll), x * Math.sin(roll) + y1 * Math.cos(roll), z1];
}

/** 두 테를 한 칸씩 깊이로 견주어 서로 맞물리게 겹친다. 허브의 눈이 사이에 끼도록 앞뒤 두 장으로 나눈다. */
function wheels(pair) {
  const hits = new Map();
  pair.forEach((wheel, id) => {
    for (let a = 0; a < Math.PI * 2; a += 0.02) {
      for (let b = 0; b < Math.PI * 2; b += 0.1) {
        const out = [Math.cos(a) * Math.cos(b), Math.sin(a) * Math.cos(b), Math.sin(b)];
        const [nx, ny] = onRim(wheel, out);
        const [x, y, z] = onRim(wheel, out.map((v, i) => v * wheel.tube + [Math.cos(a), Math.sin(a), 0][i] * wheel.reach));
        const at = `${Math.round(HUB.x + x)},${Math.round(HUB.y + y)}`;
        if ((hits.get(at)?.z ?? -99) < z) hits.set(at, { z, id, light: lambert(nx * 0.9, ny * 0.9) });
      }
    }
  });
  const [back, front] = [new Canvas(32, 32), new Canvas(32, 32)];
  for (const [at, { z, id, light }] of hits) {
    const [x, y] = at.split(',').map(Number);
    const covered = [[1, 0], [-1, 0], [0, 1], [0, -1]].some(([ox, oy]) => {
      const next = hits.get(`${x + ox},${y + oy}`);
      return next && next.id !== id && next.z > z;
    });
    (id === 1 && z < 0 ? back : front).set(x, y, covered ? 'ink' : tone(GOLDS[id], 0.4 + light * 0.5));
  }
  return { back, front };
}

const WHEEL = { ...ANGEL, a: 'blue3', A: 'blue2' };
const wheelPart = (rows) => sprite(rows, WHEEL);
const hubEye = wheelPart([
  '...GGgg..',
  '.GGWWWgg.',
  'GWaaaWWwg',
  'GaAeeaWwo',
  'gaAeeaWpo',
  '.ggaaapo.',
]);
/** 네 귀의 날개. 바깥 가장자리는 매끈하게 끝으로 모이고, 깃은 안쪽에서 층층이 갈라진다. 아래 것은 뒤집어 쓴다. */
const cornerWings = [
  wheelPart([
    'WWW......',
    'WWWWW....',
    'PpwWWW...',
    '.WWpwWWW.',
    '.PpWWpwWW',
    '...PwWpwW',
    '...WWpwww',
    '....PpWWw',
    '......Pww',
  ]),
  wheelPart([
    '.WW......',
    'WWWWW....',
    'WWWWWWW..',
    'PpwwWWWW.',
    '.WWWpwwWW',
    '..PpWWpwW',
    '...WWpwww',
    '...PpWWww',
    '.....PPww',
  ]),
];
const rimEye = wheelPart(['WWW', 'WeW', 'WWw']);
/** 테에 박힌 눈의 자리. 둘째 장에서는 테가 돌아간 만큼 옮겨 간다. */
const RIM_EYES = [
  [[14, 3], [5, 11], [24, 16], [14, 23]],
  [[8, 5], [21, 5], [8, 21], [22, 20]],
];

const wheelAngel = [0, 1].map((n) => {
  const { back, front } = wheels(WHEELS[n]);
  const wing = cornerWings[n];
  return layered(
    32, 32,
    [[wing, 1, 1]],
    [[wing.flipX(), 22, 1]],
    [[wing.flipY(), 1, 19]],
    [[wing.flipY().flipX(), 22, 19]],
    [[back, 0, 0]],
    [[hubEye, 11, 11]],
    [[front, 0, 0]],
    ...RIM_EYES[n].map(([x, y]) => [[rimEye, x, y]]),
  );
});

const MAIDEN = {
  k: 'ink', h: 'ink2', H: 'ink3', T: 'stone1',
  L: 'skin3', s: 'skin2', S: 'skin1', c: 'rose', e: 'ink', m: 'red2',
  R: 'red2', r: 'red1', d: 'red0', q: 'rose',
  G: 'gold3', g: 'gold2', o: 'gold1', J: 'jade3', j: 'jade2', D: 'jade1',
  W: 'paper3', w: 'paper2', p: 'paper1', a: 'blue5', b: 'blue4', B: 'blue3', A: 'blue2',
};
const maiden = (rows) => sprite(rows, MAIDEN);

/** 굵기 두 칸짜리 비단띠. 지나는 점들을 둥글게 이어 긋고, 위쪽 칸을 밝게 한다. */
function ribbon(canvas, points) {
  const at = (i) => points[Math.max(0, Math.min(points.length - 1, i))];
  const cells = [];
  for (let i = 0; i < points.length - 1; i++) {
    const [p, q, r, z] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    for (let t = 0; t < 1; t += 0.04) {
      const mix = (k) =>
        0.5 *
        (2 * q[k] +
          (r[k] - p[k]) * t +
          (2 * p[k] - 5 * q[k] + 4 * r[k] - z[k]) * t * t +
          (3 * q[k] - p[k] - 3 * r[k] + z[k]) * t ** 3);
      cells.push([Math.round(mix(0)), Math.round(mix(1))]);
    }
  }
  for (const [x, y] of cells) canvas.rect(x, y, 2, 2, 'blue4');
  for (const [x, y] of cells) canvas.set(x, y, 'blue5');
  for (const [x, y] of cells) if (canvas.get(x + 1, y + 1) && !canvas.get(x + 1, y + 2)) canvas.set(x + 1, y + 1, 'blue3');
  return canvas;
}

const maidenHead = maiden([
  '..hhGGhh.',
  '.hTHggHhh',
  'hTHhhHhhh',
  'hLLgRghhh',
  'LLsLLLshh',
  'LeLLesShh',
  'LeLLesShh',
  'cLLLscShh',
  '.LLmsSkh.',
  '..sss....',
]);
/** 두 고리로 틀어 올린 머리. 고리 속으로 뒤가 비친다. */
const loops = maiden([
  '.kkk.....kkk.',
  'kTHhk...kTHhk',
  'kH.hhk.kHh.hk',
  'kh..hk.kh..hk',
  'khh..hkh..hhk',
  '.khh.hkh.hhk.',
  '..khhGgGhhk..',
]);
const maidenBody = maiden([
  '...WWrWw....',
  '..WWWrwwp...',
  '..WWRrRwp...',
  '..gGGGggo...',
  '..RRRrRrr...',
  '..qRRrRrrd..',
  '.qqRRrRRrd..',
  '.qRRrRRrRrd.',
  '.qRRrRRrRrd.',
  'qqRRrRRrRrdd',
  'qRRrRRRrRrrd',
  'qRRrRRRrRrrd',
]);
const sleeve = maiden([
  '...gW',
  '.JRgW',
  'BJRgW',
  'BJRg.',
  'BJR..',
  'B....',
]);
const palm = maiden(['L.', 'sL']);
const cloudSeats = [
  maiden([
    '......WWWWWa.........',
    '.WWWWWWWWWWWWWWWW....',
    'WWWBBBWWWWWWWWWWWWW..',
    'WWBaaaBWWWWBBBWWWWWaa',
    'aWBaBaBaWWBaaaBWaBBb.',
    '.aaBBaabbaBaBBaabbbb.',
    '...bbbbb..bbbbbbbb...',
  ]),
  maiden([
    '.......WWWWWa........',
    '..WWWWWWWWWWWWWWWW...',
    '.WWWBBBWWWWWWWWWWWWW.',
    'WWWBaaaBWWWWBBBWWWWWa',
    '.aWBaBaBaWWBaaaBWaBB.',
    '..aaBBaabbaBaBBaabbb.',
    '....bbbbb..bbbbbb....',
  ]),
];

/** 목 뒤로 둘러 두 손을 지나 나부끼는 비단띠의 길. */
const STREAMERS = [
  [[1, 20], [1, 18], [1, 14], [1, 11], [3, 7], [7, 5], [15, 5], [19, 7], [21, 11], [21, 16], [19, 19], [21, 23]],
  [[2, 21], [1, 18], [1, 14], [1, 11], [3, 7], [7, 6], [15, 6], [19, 7], [21, 11], [21, 17], [20, 20], [20, 23]],
];
const cloudMaiden = [0, 1].map((n) =>
  ribbon(new Canvas(24, 32), STREAMERS[n])
    .outline('ink')
    .blit(
      layered(
        24, 32,
        [[maidenBody, 6, 13 + n]],
        [[cloudSeats[n], 1, 23]],
        [[palm, 2, 15 + n], [palm.flipX(), 20, 15 + n]],
        [[sleeve, 3, 14 + n], [sleeve.flipX(), 16, 14 + n]],
        [[maidenHead, 7, 5 + n]],
      ),
    )
    .blit(loops, 5, n),
);

const SONGBIRD = {
  ...MAIDEN,
  Y: 'gold3', y: 'gold2',
  n: 'wood2', N: 'wood1', M: 'wood2', U: 'wood4', u: 'wood3', t: 'paper3',
};
const songbird = (rows) => sprite(rows, SONGBIRD);
const crown = songbird([
  '....Y.....',
  '...YYy....',
  '.Y.YRy.y..',
  '.YYYryyYo.',
  '.yRYyyyRo.',
  '..yyyyoo..',
]);
/** 둘째 장에서는 입을 벌려 노래한다. */
const songHeads = [
  songbird([
    '.hhhhhh.',
    'hhLLLhhh',
    'hLLmLLsh',
    'LeLLesSh',
    'LeLLesSy',
    'cLLLscSy',
    '.LLmsSh.',
    '..sssS..',
  ]),
  songbird([
    '.hhhhhh.',
    'hhLLLhhh',
    'hLLmLLsh',
    'LeLLesSh',
    'LeLLesSy',
    'cLLmscSy',
    '.LLrsSh.',
    '..sssS..',
  ]),
];
const birdBody = songbird([
  '...RRRRrr...',
  '..YYYRRrr...',
  '.YYYyyyyy...',
  '.YYyyyyyyo..',
  'YYYyyyyyyyo.',
  'YYyyyyyyyyo.',
  'YYyyYyyyyyoo',
  '.YyyyyyYyyoo',
  '.oyyYyyyyoo.',
  '..oyyyyyyoo.',
  '...oyyyyoo..',
  '....oo..oo..',
]);
/** 옥, 금, 붉은빛, 푸른빛이 층을 이룬 날개. 끝이 꽁지 쪽으로 갈라진다. */
const birdWing = songbird([
  '.JJJj.....',
  'JJjJjj....',
  'JjJjjYy...',
  'jJjjYyRR..',
  'DjjYyRRrBa',
  '.DjYyRrBaB',
  '..DyRRrBBA',
  '...oRrBBA.',
  '....rBBA..',
]);
const birdLegs = [
  songbird(['..yo..yo..', '..o...o...', '..o...o...', 'oooo.oooo.']),
  songbird(['..yo..yo..', '..o....o..', '.oo....o..', '.....oooo.']),
];
const bipa = songbird([
  'nn.........',
  '.nNn.......',
  '..NnN......',
  '.nnnMn.....',
  '....nMn....',
  '.....nMUU..',
  '.....UtUUUu',
  '....UUUtUuu',
  '....UUUUtuu',
  '....UNNuutu',
  '....uuNNuuM',
  '.....uuuMM.',
  '......MMM..',
]);
const farArm = songbird(['JR....', 'JRRr..', '.RRRrr', '..rrrr']);
const fingers = songbird(['.Ls', 'Ls.']);
const strum = songbird(['...Rr.', '..JRRr', 'LsJRRr', 'sSJrr.']);

/** 휘어 늘어지는 꽁지깃 하나. 가운데가 넓고 끝이 뾰족하며, 넓은 곳에 둥근 무늬가 있다. */
function plume([light, mid, dark, spot], path) {
  const canvas = new Canvas(28, 30);
  const [p, q, r, z] = path;
  const on = (t, k) => (1 - t) ** 3 * p[k] + 3 * (1 - t) ** 2 * t * q[k] + 3 * (1 - t) * t * t * r[k] + t ** 3 * z[k];
  for (let t = 0; t <= 1; t += 0.01) {
    const [dx, dy] = [on(t + 0.01, 0) - on(t - 0.01, 0), on(t + 0.01, 1) - on(t - 0.01, 1)];
    const length = Math.hypot(dx, dy) || 1;
    const half = t < 0.7 ? 0.9 + t : 1.6 * Math.sqrt(Math.max(0, (1 - t) / 0.3));
    for (let w = -half; w <= half; w += 0.25) {
      const [x, y] = [on(t, 0) - (dy / length) * -w, on(t, 1) + (dx / length) * -w];
      const lit = w / half;
      canvas.set(Math.round(x), Math.round(y), lit > 0.3 ? light : lit > -0.4 ? mid : dark);
    }
  }
  const [x, y] = [0, 1].map((k) => Math.round(on(0.72, k)));
  return canvas.set(x, y, spot).set(x, y + 1, spot).outline('ink');
}
/** 아래 깃부터. 가장 긴 깃은 옥빛 풀 위에서도 보이게 붉다. */
const PLUMES = [
  ['blue4', 'blue3', 'blue2', 'gold3'],
  ['jade3', 'jade2', 'jade1', 'gold3'],
  ['red3', 'red2', 'red1', 'gold3'],
];
const TAILS = [
  [
    [[17, 22], [21, 25], [24, 21], [25, 18]],
    [[17, 21], [23, 20], [22, 10], [26, 11]],
    [[17, 20], [22, 15], [19, 2], [25, 3]],
  ],
  [
    [[17, 23], [21, 26], [24, 23], [25, 20]],
    [[17, 22], [23, 21], [22, 13], [26, 13]],
    [[17, 21], [22, 16], [20, 4], [25, 5]],
  ],
];
const kalavinka = [0, 1].map((n) => {
  const canvas = new Canvas(28, 30);
  TAILS[n].forEach((path, i) => canvas.blit(plume(PLUMES[i], path)));
  return canvas.blit(
    layered(
      28, 30,
      [[birdLegs[n], 9, 25], [birdBody, 7, 14 + n]],
      [[birdWing, 13, 16]],
      [[songHeads[n], 8, 6 + n]],
      [[crown, 7, 1 + n]],
      [[farArm, 4, 14 + n]],
      [[bipa, 1, 9 + n]],
      [[strum, 9, 16 + n]],
    ).blit(fingers, 4, 12 + n),
  );
});

export const beasts = {
  trumpet_angel: trumpetAngel,
  guardian_angel: guardianAngel,
  wheel_angel: wheelAngel,
  cloud_maiden: cloudMaiden,
  kalavinka,
};
