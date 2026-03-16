import { Canvas, sprite } from '../../lib/canvas.mjs';
import { lambert, tone } from '../../lib/shading.mjs';
import { colorIndex } from '../../palette.mjs';

const AROUND = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/**
 * 가장자리 한 칸을 비우고 바깥 먹선을 한 칸으로 고르게 한다. 조각마다 미리 두른 먹선이 겹쳐 두꺼워진 곳과
 * 조각 사이에 고인 먹은 걷어 내고, 맨살이 드러난 곳에는 먹선을 채운다.
 */
function edge(canvas) {
  const ink = colorIndex('ink');
  const near = (x, y, test) => AROUND.some(([dx, dy]) => test(canvas.get(x + dx, y + dy)));
  const each = (visit) => {
    for (let y = 0; y < canvas.height; y++) for (let x = 0; x < canvas.width; x++) visit(x, y, canvas.get(x, y));
  };
  const flesh = (color) => color !== 0 && color !== ink;
  each((x, y) => {
    if (x === 0 || y === 0 || x === canvas.width - 1 || y === canvas.height - 1) canvas.set(x, y, 0);
  });
  for (let worn = [null]; worn.length; ) {
    worn = [];
    each((x, y, color) => {
      if (color === ink && near(x, y, (c) => c === 0) && !near(x, y, flesh)) worn.push([x, y]);
    });
    for (const [x, y] of worn) canvas.set(x, y, 0);
  }
  const bare = [];
  const pinhole = (x, y) => !near(x, y, (c) => c === 0);
  each((x, y, color) => color === 0 && (near(x, y, flesh) || pinhole(x, y)) && bare.push([x, y]));
  for (const [x, y] of bare) canvas.set(x, y, ink);
  return canvas;
}

const assemble = (width, height, ...parts) => {
  const canvas = new Canvas(width, height);
  for (const [part, dx, dy] of parts) canvas.blit(part, dx, dy);
  return edge(canvas);
};

/** 겹치는 곳에서 뭉개지지 않게 먹선을 미리 두른 조각. */
const inked = (rows, legend) => new Canvas(rows[0].length + 2, rows.length + 2).map(rows, legend, 1, 1).outline('ink');

/**
 * 뿌리에서 살이 뻗고 그 사이에 막이 늘어진 날개. tips는 앞전부터 차례로 놓은 살 끝이고,
 * skin은 살에 가까운 밝은 색부터 접힌 그늘까지다. sag가 클수록 막의 끝이 깊이 파인다.
 */
function membrane(canvas, [rx, ry], tips, { rib, skin, sag = 0.4 }) {
  for (let i = 0; i + 1 < tips.length; i++) {
    const [ax, ay, bx, by] = [tips[i][0] - rx, tips[i][1] - ry, tips[i + 1][0] - rx, tips[i + 1][1] - ry];
    const det = ax * by - ay * bx;
    for (let y = 0; y < canvas.height; y++) {
      for (let x = 0; x < canvas.width; x++) {
        const [px, py] = [x - rx, y - ry];
        const [u, v] = [(px * by - py * bx) / det, (ax * py - ay * px) / det];
        if (u < 0 || v < 0 || u + v === 0) continue;
        const fold = v / (u + v);
        if (u + v > 1 - 4 * sag * fold * (1 - fold)) continue;
        canvas.set(x, y, skin[Math.min(skin.length - 1, Math.floor(fold * skin.length))]);
      }
    }
  }
  for (const [x, y] of tips) canvas.line(rx, ry, x, y, rib);
  return canvas;
}

/** 점들을 부드럽게 잇는 곡선(캣멀롬). */
function through(points, step = 0.04) {
  const at = (i) => points[Math.max(0, Math.min(points.length - 1, i))];
  const out = [];
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    for (let t = 0; t < 1; t += step) {
      out.push([0, 1].map((k) => 0.5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * t * t + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * t ** 3)));
    }
  }
  return [...out, points.at(-1)];
}

/**
 * 휘어지는 굵은 줄 한 가닥. ramp는 어두운 색부터다. halo는 겹치는 곳이 갈리게 두르는 먹선이다.
 * thin이면 끝으로 갈수록 가늘어지고, twisted면 밧줄처럼 비스듬한 홈이 파이고, suckers는 빨판의 색이다.
 * ball이 있으면 줄이 감고 있는 그 덩이의 그늘을 함께 받는다.
 */
function strand(canvas, points, radius, { ramp, dim = 0, thin = false, halo = !thin, twisted = false, ball, suckers }) {
  const spine = through(points);
  const girth = (i) => (thin ? 0.7 + (radius - 0.7) * (1 - i / spine.length) ** 0.8 : radius);
  if (halo) spine.forEach(([x, y], i) => canvas.ellipse(x, y, girth(i) + 1, girth(i) + 1, 'ink'));
  const skin = new Map();
  let along = 0;
  spine.forEach(([cx, cy], i) => {
    const [[ax, ay], [bx, by]] = [spine[Math.max(0, i - 1)], spine[Math.min(spine.length - 1, i + 1)]];
    const length = Math.hypot(bx - ax, by - ay) || 1;
    const r = girth(i);
    along += length / 2;
    for (let y = Math.floor(cy - r); y <= cy + r; y++) {
      for (let x = Math.floor(cx - r); x <= cx + r; x++) {
        const off = Math.hypot(x - cx, y - cy);
        if (off > r) continue;
        const key = y * 100 + x;
        if ((skin.get(key)?.off ?? 99) <= off) continue;
        const across = ((bx - ax) * (y - cy) - (by - ay) * (x - cx)) / length;
        skin.set(key, { x, y, off, along, across, light: lambert(((x - cx) / r) * 0.85, ((y - cy) / r) * 0.85) });
      }
    }
  });
  for (const { x, y, along: a, across, light } of skin.values()) {
    const groove = twisted && (a + across * 0.8 + 200) % 3.5 < 1.1;
    const whole = ball ? lambert(((x - ball.x) / ball.rx) * 0.75, ((y - ball.y) / ball.ry) * 0.75) * 0.36 - 0.16 : 0;
    canvas.set(x, y, tone(ramp, 0.44 + light * 0.4 + whole - (groove ? 0.27 : 0) - dim));
    if (suckers && a % 3.4 < 1 && Math.abs(across - 0.6) < 0.5 && a > 3) canvas.set(x, y, suckers);
  }
  return canvas;
}

/** 먹선을 두른 살덩이. 뒤에서 앞 순서로 겹친다. */
function lump(canvas, [cx, cy, rx, ry], ramp, dim = 0) {
  const round = (grow, paint) => {
    for (let y = Math.ceil(cy - ry - grow); y <= cy + ry + grow; y++) {
      for (let x = Math.ceil(cx - rx - grow); x <= cx + rx + grow; x++) {
        const [nx, ny] = [(x - cx) / (rx + grow), (y - cy) / (ry + grow)];
        if (nx * nx + ny * ny < 0.97) canvas.set(x, y, paint(nx, ny));
      }
    }
  };
  round(1, () => 'ink');
  round(0, (nx, ny) => tone(ramp, 0.42 + lambert(nx * 0.95, ny * 0.95) * 0.52 - dim));
  return canvas;
}

// 외계인 정찰병
const SCOUT = {
  R: 'blue4', r: 'blue3', w: 'paper3', g: 'blue1', G: 'blue2',
  J: 'jade3', j: 'jade2', d: 'jade1', e: 'ink', p: 'blue5',
  S: 'paper1', s: 'stone3', t: 'stone2', T: 'stone1', k: 'ink3', y: 'gold2', Y: 'gold3', o: 'gold1',
  C: 'plum3', c: 'plum2', q: 'plum0',
};
const scout = (rows) => sprite(rows, SCOUT);
/** 둥근 유리 투구와 눈 셋. brow는 이마의 눈 세 줄이다. */
const scoutHead = (brow) =>
  scout([
    '...Yy.......Yy...',
    '....t......t.....',
    '......RRRRRr.....',
    '....RRwwgggrr....',
    '...RwwgjjjggrR...',
    `..RwwJ${brow[0]}jjjggr..`,
    `..RwJJ${brow[1]}jjjdgr..`,
    `.RwgJJ${brow[2]}jjjddgr.`,
    '.RgeeeJjjeeejdgr.',
    '.RgpeeeJeepeedGr.',
    '.rgjpeejeeeejdGr.',
    '..rgjeejjeejdGr..',
    '..rggjjjjjddGGr..',
    '...rrgjkkdGGrr...',
    '..sssstttttTTTT..',
  ]);
const scoutBody = [
  scout([
    '...CSSSyYyttCCc....',
    '.JjSSsyyYottCCccc..',
    '.J.Ss.SsYotcCcccq..',
    '......SsssttcCcccq.',
    '......yyoooocCcccqq',
    '......SsssttTcccqq.',
    '......SssttTTcc.q..',
    '.....SSst..ssTc....',
    '....JJjj..JJjd.....',
  ]),
  scout([
    '.JjSSSsyyottCCcc...',
    '.J.Ss.SsYotcCcccc..',
    '......SsssttcCccccq',
    '......yyoooocCccccq',
    '......SsssttTccccq.',
    '.....SSstttTTccc...',
    '....JJst..ssT.c....',
    '....jj...JJjd......',
  ]),
];
const scoutRod = scout(['.p.', 'pwp', 'pwp', '.p.', 'yoo', '.s.', '.t.', '.t.', '.T.', '.s.', '.t.', '.t.', '.t.', '.T.', '.T.', '.k.', '.k.']);
const scoutHand = scout(['J', 'j', 'j']);
const alienScout = [
  assemble(22, 26, [scoutHead(['eee', 'epe', 'jej']), 4, 1], [scoutBody[0], 2, 16], [scoutRod, 1, 8], [scoutHand, 2, 17]),
  assemble(22, 26, [scoutHead(['jjj', 'eee', 'jjj']), 4, 2], [scoutBody[1], 2, 17], [scoutRod, 1, 6], [scoutHand, 2, 17]),
];

// 외계 포식자
const STALKER = {
  h: 'rose', r: 'plum2', d: 'red0', D: 'plum0', M: 'plum3',
  W: 'paper3', w: 'paper1', s: 'stone2', E: 'jade3', g: 'paper3',
};
/** 누운 초승달. 앞으로 기울었고, 눈은 줄 하나로 이어져 있다. */
const stalkerHead = inked([
  '...................h',
  '..................hr',
  'h...............hhMd',
  'hr............hhMrd.',
  'hMr.......hhhhMrrrd.',
  '.hMrhhhhhhMMrrEEEd..',
  '.drrrrrrrrEEEEErrd..',
  '..EEgEEEEEErrrrdd...',
  '...EEErrrrrdddd.....',
  '.....ddddddd........',
], STALKER);
/** 머리를 받치는 목과 앞가슴. 머리 밑에 바로 붙는다. */
const stalkerNeck = sprite([
  'khrrdk....',
  'khrrdk....',
  '.khrrdk...',
  '.khMrrdk..',
  'khMrrrrdk.',
  'khrrrrrrdk',
  'khrrrrrrdk',
  '.kdrrrrdk.',
  '..kddddk..',
], { ...STALKER, k: 'ink' });
/** 마디 넷으로 갈린 등딱지. */
const stalkerBelly = inked([
  '..........hhh..',
  '......hhhhdMrh.',
  '...hhhMMrdrrrdh',
  '.hhMdMrrdrrrdrd',
  'hMMdrrrdrrrdrd.',
  'drdrrrdrrrdrd..',
  '.ddddddddddD...',
  '...DDDDDDD.....',
], STALKER);
const stalkerArms = [
  inked([
    '...hhhh...',
    '.hhMMrrr..',
    'hMrrddrrr.',
    'WWrd..drrr',
    'WWw....ddr',
    'WWw......d',
    'WWw.......',
    '.WWw......',
    '.WWw......',
    '..WWw.....',
    '....Ws....',
  ], STALKER),
  inked([
    '..hhhhh...',
    'hhMMrrrr..',
    'hrrrddrrr.',
    'WWrd..drrr',
    'WWw....ddr',
    '.WWw.....d',
    '.WWWw.....',
    '..WWWw....',
    '....WWWs..',
    '......WWs.',
  ], STALKER),
];
/** 뒤쪽 앞발은 낫만 보인다. */
const stalkerFarBlade = [
  sprite(['wwd...', 'www...', 'wws...', 'wws...', '.wws..', '.wwws.', '..wws.', '....ws'], STALKER),
  sprite(['wwd...', 'www...', '.wws..', '.wwws.', '..wwws', '....ws'], STALKER),
];
const stalkerLegs = [
  sprite([
    '..hrd..rrd.',
    '..hrd...hrd',
    '..hr....hrd',
    '.hrd.....hr',
    '.hr......hr',
    '.rd......hr',
    '.r........r',
    '.d........d',
  ], STALKER),
  sprite([
    '..hrd..rrd.',
    '..hrd...hrd',
    '...hr...hr.',
    '...hr...hr.',
    '...rd..hrd.',
    '...hr..hr..',
    '....r..r...',
    '....d..d...',
  ], STALKER),
];
const voidStalker = [
  assemble(28, 26,
    [stalkerFarBlade[0], 10, 16], [stalkerLegs[0], 16, 17], [stalkerBelly, 11, 10],
    [stalkerHead, 1, 0], [stalkerNeck, 8, 10], [stalkerArms[0], 0, 13]),
  assemble(28, 26,
    [stalkerFarBlade[1], 9, 18], [stalkerLegs[1], 16, 17], [stalkerBelly, 11, 11],
    [stalkerHead, 0, 1], [stalkerNeck, 7, 11], [stalkerArms[1], 0, 14]),
];

// 우주에서 온 색
/** 스러지는 가장자리부터 하얗게 타는 속까지. 분홍, 옥, 금. */
const HUES = [
  ['plum2', 'plum3', 'rose', 'rose', 'paper2', 'paper3'],
  ['jade1', 'jade2', 'jade3', 'jade3', 'blue5', 'paper3'],
  ['gold1', 'gold2', 'gold2', 'gold3', 'gold3', 'paper3'],
];
/** 빛 한가운데의 빈자리. 아무것도 비치지 않는다. */
const HOLLOW = [
  sprite(['..k.', '.kk.', 'kkkq', 'kkkq', 'kkkq', '.kkq', '..q.'], { k: 'ink', q: 'plum2' }),
  sprite(['.k..', '.kk.', 'kkkq', 'kkkq', '.kkq', '.kq.', '..q.'], { k: 'ink', q: 'plum2' }),
];

/**
 * 한 덩이에서 뻗어 나와 휘는 빛 갈래들 [뿌리, 휘는 곳, 끝, 굵기].
 * 칸마다 가장 밝은 갈래의 빛깔이 되고, 장면이 바뀌면 세 빛깔이 자리를 바꾼다.
 */
function strangeLight(turn, tongues) {
  const canvas = new Canvas(32, 32);
  for (let y = 1; y < 31; y++) {
    for (let x = 1; x < 31; x++) {
      let [best, hue, sum] = [0, 0, 0];
      const px = x + Math.sin(y * 0.6 + turn * 2.4) * (y < 18 ? 0.9 : 0.3);
      tongues.forEach(([[ax, ay], [bx, by], [ex, ey], thick], i) => {
        let glow = 0;
        for (let t = 0; t <= 1; t += 0.02) {
          const [a, b, c] = [(1 - t) ** 2, 2 * t * (1 - t), t * t];
          const radius = thick * (1 - t) ** 0.8 + 0.8;
          const off = Math.hypot(px - a * ax - b * bx - c * ex, y - a * ay - b * by - c * ey) / radius;
          if (off < 1) glow = Math.max(glow, (1 - off) * (1.1 - t * 0.6));
        }
        sum += glow;
        if (glow > best) [best, hue] = [glow, (i + turn) % 3];
      });
      if (best > 0) canvas.set(x, y, HUES[hue][Math.min(5, Math.floor((best * 0.6 + sum * 0.18) * 6))]);
    }
  }
  return canvas.blit(HOLLOW[turn], 11, 15).outline('ink');
}
const strangeColor = [
  strangeLight(0, [
    [[12, 18], [3, 13], [8, 3], 5.5], [[14, 16], [15, 8], [13, 1], 4.5], [[17, 17], [21, 11], [21, 3], 5.5],
    [[18, 19], [27, 17], [29, 8], 5], [[16, 21], [27, 24], [30, 17], 5], [[14, 22], [21, 27], [27, 25], 4.5],
    [[12, 21], [13, 26], [18, 28], 5], [[10, 19], [3, 22], [2, 15], 5], [[10, 20], [7, 24], [8, 26], 5],
  ]),
  strangeLight(1, [
    [[12, 18], [4, 11], [11, 1], 5.5], [[14, 16], [17, 9], [17, 3], 4.5], [[17, 17], [22, 12], [26, 3], 5.5],
    [[18, 19], [27, 19], [30, 11], 5], [[16, 21], [25, 26], [30, 21], 5], [[14, 22], [18, 28], [24, 27], 4.5],
    [[12, 21], [10, 27], [14, 28], 5], [[10, 19], [2, 20], [3, 9], 5], [[10, 20], [5, 24], [5, 27], 5],
  ]),
];

// 미고
const MIGO = {
  h: 'paper2', r: 'rose', d: 'plum2', D: 'plum1', k: 'ink',
  P: 'paper3', p: 'paper1', s: 'stone3', S: 'stone2', q: 'plum2', K: 'ink2', J: 'jade3', j: 'jade2', G: 'blue5', t: 'stone3',
};
/** 주름진 갓에 끝이 빛나는 더듬이가 돋았다. 갓 밑의 주름살이 옥빛으로 새어 나온다. */
const migoHead = inked([
  '....J...J...J..',
  '.J...t..t..t..J',
  '..t.PPPPPPp..t.',
  '...PPqqPPPppt..',
  '.PPqPPPqqPPpps.',
  'PPPPqqPPPPqppsS',
  'PqqPPPPqqPPpqsS',
  '.ssssssssssssS.',
  '.GjJKJjJKJjKK..',
  '..KJGJKJjKK....',
  '....pppsS......',
  '....ppssS......',
], MIGO);
const migoShell = inked([
  '...hhhhhh...',
  '.hhrrrrrrdd.',
  'hhrrrrrrrrdd',
  'hrhhrrrrrrdd',
  'hrrrrrrrrddD',
  '.dddddddddD.',
  '.hhrrrrrrdD.',
  '.hrrrrrrddD.',
  '..dddddddD..',
  '..hrrrrrdD..',
  '...ddddDD...',
  '...hrrrd....',
  '....ddD.....',
], MIGO);
const migoClaws = [
  inked([
    '...hhhh..',
    '.hhrrrrr.',
    'hrrrrrrrd',
    'hrd..rrrd',
    'd.....rrd',
    '....hrrrd',
    'hhhhrrrd.',
    '.rrrrdd..',
  ], MIGO),
  inked([
    '...hhhh..',
    '.hhrrrrr.',
    'hrrrrrrrd',
    'hrdkkrrrd',
    'hhhhrrrrd',
    '.rrrrrrd.',
    '...rrdd..',
  ], MIGO),
];
const migoSmallClaw = inked(['.hhhh..', 'rrrrrh.', 'rrrrrrh', 'rrdkkkd', 'rrd....', 'rrrhhh.', '.drrrr.'], MIGO);
const migoLegs = sprite(['.rd.....rd..', '.rd......rd.', 'rd........rd', 'd..........d'], MIGO);
const MIGO_WING = { rib: 'blue5', skin: ['blue4', 'blue4', 'blue3'], sag: 0.2 };
const migoWings = (left, right) =>
  membrane(membrane(new Canvas(32, 32), [12, 16], left, MIGO_WING), [19, 16], right, MIGO_WING).outline('ink');
const migoArm = inked(['..hhr', '.hrrd', 'hrrd.', 'rrd..'], MIGO);
const miGo = [
  assemble(32, 32,
    [migoWings([[1, 2], [1, 9], [3, 14]], [[30, 2], [30, 9], [28, 14]]), 0, 0],
    [migoLegs, 10, 26], [migoSmallClaw, 21, 19], [migoShell, 9, 13], [migoArm.flipX(), 18, 15], [migoArm, 6, 15],
    [migoHead, 6, 1], [migoClaws[0], 0, 18]),
  assemble(32, 32,
    [migoWings([[1, 8], [1, 14], [5, 17]], [[30, 8], [30, 14], [26, 17]]), 0, 0],
    [migoLegs.flipX(), 10, 25], [migoSmallClaw, 21, 20], [migoShell, 9, 12], [migoArm.flipX(), 18, 15], [migoArm, 6, 15],
    [migoHead, 6, 0], [migoClaws[1], 0, 19]),
];

// 라후
const RAHU = {
  k: 'ink', i: 'ink3', s: 'stone1', S: 'stone2', y: 'gold3', Y: 'gold2', o: 'gold1', w: 'paper3', W: 'paper2', v: 'paper1',
};
const RAHU_RAMP = ['ink', 'ink2', 'ink2', 'plum0', 'ink3', 'ink3'];

const inEllipse = (x, y, [cx, cy, rx, ry]) => ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1;

/** 일식의 테. 불꽃이 바깥으로 튄다. */
function corona(canvas, [cx, cy], radius, turn) {
  for (let y = 1; y < canvas.height - 1; y++) {
    for (let x = 1; x < canvas.width - 1; x++) {
      const angle = Math.atan2(y - cy, x - cx);
      const flare = Math.abs(Math.sin(angle * 5.5 + turn * 1.1)) ** 9 * 2.9 + Math.abs(Math.sin(angle * 3.5 + 1 - turn * 0.9)) ** 12 * 1.4;
      const out = Math.hypot(x - cx, y - cy) - radius;
      if (out > 1.2 + flare) continue;
      canvas.set(x, y, out > 2.4 ? 'red2' : out > 1.4 ? 'gold1' : out > 0.6 ? 'gold2' : out > -0.7 ? 'gold3' : out > -1.5 ? 'gold1' : 'ink');
    }
  }
  return canvas;
}

const rahuBrow = sprite([
  '......s..............s.......',
  '.....sS.............sS...s...',
  '.s...sSi...s.......sSs..sS...',
  '.sS.sSSs..sSi....ssSSissSs...',
  '..sSSSSsisSsssssSSSSSSSSs....',
  '.kksSSSSssSssssSSSSSkkkkkk...',
  '.kYkkkSSsisisSSSSkkkyyYYokk..',
  '.kwyyokkSsssssSkkyywwyYokk...',
  '..kwwyyokssisskyywwwyYokk....',
  '..kkyyyYkisssikYyyyYookk.....',
  '...kkkkkisSSssikkkkkkkk......',
  '....iisisSSSssiissii.........',
  '...iissksSSssksiii...........',
  '..iisskkkssskkksii...........',
], RAHU);
const rahuUpperFangs = sprite([
  '..sSSSSSSSSSSSSSSSs..',
  'sSsswWkkwWWkkwWWvkssi',
  'skkkwWkkwWWkkwWWvkkks',
  'k...wv..wWv..wWWv...k',
  '....wv...Wv...WWv....',
  '.....v...v....Wv.....',
  '..............Wv.....',
  '..............v......',
], RAHU);
const rahuLowerFangs = sprite([
  '....w........w....',
  '....Wv......wW....',
  '...wWv.w...wWv.w..',
  'i..wWv.Wv..wWv.Wvi',
  'iikWWvkWvkkWWvkWii',
  '.isssssssssssssi..',
  '...iissssssssi....',
], RAHU);

function rahuFrame(turn, drop) {
  const canvas = corona(new Canvas(48, 40), [27.6, 18.6], 15.4, turn);
  const [skull, jaw, muzzle] = [[25, 15, 13.5, 12.5], [17, 27 + drop, 13, 10], [14, 17, 10, 6]];
  const [mouth, sun, bite] = [[16, 27 + drop, 10.5, 7.5], [14, 26.5 + drop, 6.6, 6.6], [21, 24.5 + drop, 4.6, 4.6]];
  for (let y = 1; y < 39; y++) {
    for (let x = 1; x < 47; x++) {
      for (const part of [skull, jaw, muzzle]) {
        if (!inEllipse(x, y, part)) continue;
        canvas.set(x, y, tone(RAHU_RAMP, 0.36 + lambert(((x - part[0]) / part[2]) * 0.95, ((y - part[1]) / part[3]) * 0.95) * 0.5));
      }
      if (inEllipse(x, y, mouth)) {
        const heat = Math.hypot(x - sun[0], y - sun[1]);
        canvas.set(x, y, heat < 8 ? 'red1' : heat < 10.5 ? 'red0' : 'ink');
      }
      if (inEllipse(x, y, sun) && inEllipse(x, y, mouth) && !inEllipse(x, y, bite)) {
        const heat = Math.hypot(x - sun[0] + 1.5, y - sun[1] + 1.5);
        canvas.set(x, y, heat < 3 ? 'paper3' : heat < 5.4 ? 'gold3' : heat < 7 ? 'gold2' : 'red2');
      }
    }
  }
  return canvas.blit(rahuBrow, 5, 4).blit(rahuUpperFangs, 6, 18).blit(rahuLowerFangs, 7, 30 + drop).outline('ink');
}
const rahu = [rahuFrame(0, 0), rahuFrame(1, 1)];

// 이름 없는 날개
const WING = {
  k: 'ink', K: 'ink2', i: 'ink3', s: 'stone1', S: 'stone2', T: 'stone3', P: 'paper1', W: 'paper3',
  r: 'red0', R: 'red2', p: 'rose', o: 'wood2', y: 'wood4',
};
/** 눈이 있을 자리가 비어 있고 입만 벌어진 머리. */
const wingHeads = [
  inked([
    '......TTTT...',
    '...TTPPTTSs..',
    '.TPPPPTTSSSs.',
    'pPPTTTSssSSsi',
    'pTWTWTWrSSssi',
    '..W.W.rrRSsii',
    '......rRRSsii',
    '.....rrRRSsi.',
    '...W.WRRSssi.',
    '..TTTTTSSsi..',
    '...SSSSssi...',
  ], WING),
  inked([
    '......TTTT...',
    '...TTPPTTSs..',
    '.TPPPPTTSSSs.',
    'pPPTTTSssSSsi',
    'pTWTWTWTSsssi',
    '.kWkWkWrRSsii',
    '.TWTWTTSSsii.',
    '..TTTTTSssi..',
    '...SSSSsi....',
  ], WING),
];
const wingBody = sprite([
  '..SSss.........',
  '.SsssssSss.....',
  'SsiiiKiiisss...',
  'siiiiiiKiiisK..',
  '.iiKiiiiiKiiiK.',
  '..iiiKiiiiKKiiK',
  '...KKiiKKK.KK.K',
  '.....KKK.....K.',
], WING);
const wingFoot = sprite(['...o...', '..yoo..', '.yoyoy.', '.yoyoy.', 'yooyooy', 'y..y..y'], WING);
const NIGHT_WING = { rib: 'stone2', skin: ['ink3', 'ink3', 'ink2'], sag: 0.2 };
const FAR_WING = { rib: 'stone1', skin: ['ink3', 'ink2', 'ink2'], sag: 0.16 };
/** 앞전에만 밝은 테를 두어 어두운 바닥에서도 날개가 떠오른다. */
const nightWing = ([rx, ry], [first, ...rest], look, front) =>
  membrane(new Canvas(28, 26), [rx, ry], [first, ...rest], look).line(rx, ry, first[0], first[1], front).outline('ink');
const namelessWing = [
  assemble(28, 26,
    [nightWing([12, 13], [[4, 1], [13, 3]], FAR_WING, 'stone2'), 0, 0],
    [wingFoot, 10, 19], [wingFoot, 19, 19], [wingBody, 9, 13],
    [nightWing([14, 14], [[18, 1], [26, 4], [26, 14]], NIGHT_WING, 'stone3'), 0, 0],
    [wingHeads[0], 0, 8]),
  assemble(28, 26,
    [nightWing([12, 13], [[2, 4], [13, 6]], FAR_WING, 'stone2'), 0, 0],
    [wingFoot, 12, 19], [wingFoot, 20, 18], [wingBody, 9, 12],
    [nightWing([14, 14], [[26, 7], [26, 17], [19, 21]], NIGHT_WING, 'stone3'), 0, 0],
    [wingHeads[1], 0, 9]),
];

// 밧줄 덩이
const ROPE = { s: 'stone1', S: 'stone2', T: 'stone3', P: 'paper1', i: 'ink3', k: 'ink', w: 'paper3', W: 'paper2', y: 'gold2', Y: 'gold3', o: 'gold1', r: 'red0', R: 'red1', e: 'red2' };
const ROPE_RAMP = ['ink3', 'stone1', 'stone2', 'stone3', 'paper1'];

/** 늘 왼쪽을 보는 눈. 홍채가 크고 눈동자가 세로로 찢어졌다. */
const ropeEye = inked([
  '..PWWWTT..',
  '.WYYYwwWT.',
  'WYykyYwwWT',
  'WykkkyYwWT',
  'WykkkyYwWT',
  'WoykyywWTT',
  '.WooywWTT.',
  '..TTTTTT..',
], ROPE);
const ropeMidEye = inked(['.PWWT.', 'WYyYwT', 'YykywT', 'yykywT', 'WyoWTT', '.TTTT.'], ROPE);
const ropeSmallEye = inked(['.WWT.', 'WykyT', 'WykyT', '.TTT.'], ROPE);
/** 옆으로 벌어진 나팔 입. */
const ropeTrumpet = inked(['.PT.....', 'PrrS....', 'PrRTS...', 'TrkRTSS.', 'TrkRTSSs', 'TrkRSSss', 'SrRSss..', 'SrrSs...', '.Ss.....'], ROPE);

const EGG = { x: 21.5, y: 17.5, rx: 11.5, ry: 13 };
/** 덩이를 비스듬히 감은 한 바퀴의 앞쪽. lift는 감은 높이다. */
const winding = (lift, sway) => {
  const half = Math.sqrt(1 - lift * lift);
  return [1, 0.86, 0.6, 0.3, 0, -0.3, -0.6, -0.86, -1].map((u, i) => {
    const [x, y] = [u * half, lift + (Math.sqrt(1 - u * u) * 0.28 - 0.14) * half + Math.sin(i * 1.7 + lift * 9 + sway) * 0.05];
    return [EGG.x + (x * 0.93 + y * 0.36) * EGG.rx, EGG.y + (y * 0.93 - x * 0.36) * EGG.ry];
  });
};

function ropeFrame(k) {
  const canvas = new Canvas(40, 36);
  const sway = k ? 1.2 : -0.6;
  const hemp = { ramp: ROPE_RAMP, twisted: true };
  const wound = { ...hemp, ball: EGG };
  const back = { ...hemp, dim: 0.14 };
  const end = { ...hemp, thin: true };
  strand(canvas, [[15, 9], [10, 7], [7, 4], [10 + sway, 1.5]], 1.9, end);
  strand(canvas, [[21, 6], [19, 3], [22, 1.5], [25 - sway, 2.5]], 1.9, end);
  strand(canvas, [[31, 14], [36, 15], [38, 18], [36 + sway * 0.6, 20]], 1.9, end);
  strand(canvas, [[31, 23], [36, 25], [38, 29], [34 - sway, 30.5]], 1.9, end);
  strand(canvas, [[15, 28], [11, 32], [6, 32], [5 - sway * 0.6, 29]], 1.9, end);
  strand(canvas, [[19, 30], [18, 34], [13 + sway, 33.8]], 1.9, end);
  strand(canvas, [[25, 30], [26, 34], [31 - sway, 33.8]], 1.9, end);
  canvas.ellipse(EGG.x, EGG.y, EGG.rx, EGG.ry, 'ink2');
  strand(canvas, [[14, 24], [8, 25 + k]], 2, back);
  strand(canvas, [[28, 9], [31, 6]], 2, back);
  for (const lift of [-0.9, -0.6, -0.27, 0.07, 0.41, 0.74]) strand(canvas, winding(lift, sway), 1.9, wound);
  strand(canvas, [[27, 6], [30, 13], [25, 19], [23, 25], [27, 30]], 1.9, wound);
  canvas.blit(ropeEye, 9, 8 + k).blit(ropeMidEye, 25, 20 - k).blit(ropeSmallEye, 14, 24)
    .blit(ropeTrumpet, 0, 20 + k).blit(ropeTrumpet.flipX(), 30, 1 + k);
  return edge(canvas);
}
const ropeHorror = [ropeFrame(0), ropeFrame(1)];

// 르뤼에의 권속
const DEEP_RAMP = ['ink2', 'blue0', 'blue1', 'blue1', 'blue2', 'blue3'];
const DEEP = {
  k: 'ink', a: 'blue0', b: 'blue1', c: 'blue2', d: 'blue3', D: 'blue4', y: 'gold3', Y: 'gold2',
  l: 'leaf1', m: 'leaf2', M: 'leaf3', n: 'leaf4', s: 'stone1', S: 'stone2', T: 'stone3', i: 'ink3', J: 'jade3', j: 'jade2',
};

/** 부서진 돌문. 새긴 소용돌이가 옥빛으로 샌다. */
const sleeperDoor = inked([
  '..........TT.....',
  '..TT...TTTSSTT...',
  '..TSTTTSSssSSST..',
  '..TSSSssssssssSs.',
  '..TSssJJJJJJJsSs.',
  '..TSsJJsssssJJSSs',
  '..TSsJssJJJssJSSs',
  '.TSssJsJJsJJsJSSs',
  '.TSssJsJsssJsJSs.',
  '.TSssJsJsJJJsJSs.',
  '.TSssJsJJssssJSs.',
  '.TSssJssJJJJJJSSs',
  '.TSsssssssssssSSs',
  'TSSSSSSSiSSSSSSSs',
  'TSssssssssisssSSs',
  'TSsjjsjssisjjssSs',
  'TSssjsjjsisjssSSs',
  'TSSssssssssissSSs',
  '.TSSSSSSSSSSiSSs.',
  '..iisssssssssii..',
  '....iiiiiiiii....',
], DEEP);
const sleeperBrow = sprite([
  '.....d..........dd....',
  '...ddcc..cc..dddcccc..',
  '.ddcckkkkcccccckkkkccb',
  '.ckkkYyyykcbbckYyyyykb',
  '.bkykkyyykbbbbkykkyykb',
  '..akkkkkkabccbakkkkkab',
  '...aabbaabcccbaabbbaa.',
], DEEP);
const mossCap = sprite([
  'nnn......',
  'MMMnn....',
  'mMMMMn...',
  'l.mMMMn..',
  '..lmMmMn.',
  '...l.mMMn',
  '.....lm.m',
  '......l..',
], DEEP);
const mossTuft = sprite(['..nnn..', 'nnMMMn.', 'MMmMmMn', 'ml.ml.m', '.l..l..'], DEEP);
const sleeperClaws = sprite(['d..d..d', 'D..D..D'], DEEP);

function sleeperFrame(k) {
  const canvas = new Canvas(48, 48);
  const wing = { rib: 'blue3', skin: ['blue2', 'blue2', 'blue1'], sag: 0.13 };
  membrane(canvas, [10, 17], k ? [[1, 11], [2, 5], [9, 3]] : [[1, 9], [3, 2], [10, 1]], wing);
  membrane(canvas, [24, 19], k ? [[17, 6], [23, 5], [28, 9]] : [[18, 3], [25, 3], [28, 8]], wing);
  canvas.outline('ink');
  lump(canvas, [37, 42, 6, 5], DEEP_RAMP, 0.12);
  lump(canvas, [21, 42, 6.5, 5], DEEP_RAMP, 0.06);
  lump(canvas, [29, 25 + k, 14, 12], DEEP_RAMP);
  lump(canvas, [29, 34 + k, 12.5, 8.5], DEEP_RAMP, 0.05);
  canvas.blit(mossTuft, 24, 14 + k).blit(sleeperDoor, 29, k);
  lump(canvas, [40, 28 + k, 5.4, 6.5], DEEP_RAMP);
  lump(canvas, [41, 21.5 + k, 4.4, 3], DEEP_RAMP);
  lump(canvas, [13, 18.5 + k, 11, 11], DEEP_RAMP);
  const flesh = { ramp: ['blue0', 'blue1', 'blue2', 'blue3', 'blue4'], thin: true, halo: true, suckers: 'blue5' };
  const sway = k ? 1 : -1;
  strand(canvas, [[20, 26], [24, 31], [23 + sway, 36], [19 + sway, 38]], 2, flesh);
  strand(canvas, [[5, 26], [2, 31], [3 - sway, 36], [2 - sway * 0.5, 40]], 2, flesh);
  strand(canvas, [[17, 27], [19, 34], [17 + sway, 39], [13 + sway, 41]], 2.2, flesh);
  strand(canvas, [[8, 27], [6.5, 33], [8 - sway, 38], [5.5 - sway, 43]], 2.2, flesh);
  strand(canvas, [[12.5, 27], [13, 35], [12 + sway, 41], [9 + sway, 45]], 2.4, flesh);
  canvas.blit(sleeperBrow, 2, 18 + k).blit(sleeperClaws, 16, 44).blit(sleeperClaws, 32, 44)
    .blit(mossCap, 13, 8 + k).blit(mossTuft, 37, 24 + k);
  return edge(canvas);
}
const rlyehSleeper = [sleeperFrame(0), sleeperFrame(1)];

export const beasts = {
  alien_scout: alienScout,
  void_stalker: voidStalker,
  strange_color: strangeColor,
  mi_go: miGo,
  rahu,
  nameless_wing: namelessWing,
  rope_horror: ropeHorror,
  rlyeh_sleeper: rlyehSleeper,
};
