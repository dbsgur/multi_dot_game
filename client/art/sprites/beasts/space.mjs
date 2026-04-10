import { Canvas, sprite } from '../../lib/canvas.mjs';
import { random } from '../../lib/random.mjs';
import { foliage, lambert, tone } from '../../lib/shading.mjs';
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
      out.push(b.map((_, k) => 0.5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * t * t + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * t ** 3)));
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
    const groove = twisted && (a + across * 1.2 + 200) % 4 < 1.3;
    const whole = ball ? lambert(((x - ball.x) / ball.rx) * 0.75, ((y - ball.y) / ball.ry) * 0.75) * 0.36 - 0.16 : 0;
    canvas.set(x, y, tone(ramp, 0.44 + light * 0.4 + whole - (groove ? 0.32 : 0) - dim));
    if (suckers && a % 3.4 < 1 && Math.abs(across - 0.6) < 0.5 && a > 3) canvas.set(x, y, suckers);
  }
  return canvas;
}

/**
 * 공과 대롱을 깊이 순으로 쌓아 빚는 덩어리. 칸마다 가장 앞에 온 면의 기울기와 결을 남겼다가 한 번에 칠한다.
 * skin은 { ramp, base, gain, dim, mark }이고 ramp는 어두운 색부터다. mark는 색 이름을 돌려주면 그 색으로,
 * 수를 돌려주면 그만큼 밝기를 바꾼다. 같은 part끼리는 이음매 없이 붙고 다른 part 뒤에 가린 곳에는 먹선이 선다.
 */
class Clay {
  constructor(width, height) {
    this.width = width;
    this.height = height;
    this.hits = new Array(width * height);
    this.parts = 0;
  }

  put(x, y, hit) {
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) return;
    if (!(this.hits[y * this.width + x]?.depth >= hit.depth)) this.hits[y * this.width + x] = hit;
  }

  /** 타원 공. 가운데 [x, y, 깊이]와 반지름 [가로, 세로]. */
  ball([cx, cy, cz = 0], [rx, ry = rx], skin, part = ++this.parts) {
    const deep = Math.min(rx, ry);
    for (let y = Math.ceil(cy - ry); y <= cy + ry; y++) {
      for (let x = Math.ceil(cx - rx); x <= cx + rx; x++) {
        const [nx, ny] = [(x - cx) / rx, (y - cy) / ry];
        const inside = 1 - nx * nx - ny * ny;
        if (inside >= 0) this.put(x, y, { depth: cz + Math.sqrt(inside) * deep, nx, ny, skin, part, along: 0, across: 0, t: 0 });
      }
    }
    return this;
  }

  /** 점 [x, y, 깊이, 굵기]들을 부드럽게 잇는 대롱. */
  tube(points, skin, part = ++this.parts) {
    const spine = through(points, 0.03);
    let along = 0;
    spine.forEach(([cx, cy, cz, r], i) => {
      const [a, b] = [spine[Math.max(0, i - 1)], spine[Math.min(spine.length - 1, i + 1)]];
      const length = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      along += length / 2;
      for (let y = Math.ceil(cy - r); y <= cy + r; y++) {
        for (let x = Math.ceil(cx - r); x <= cx + r; x++) {
          const [dx, dy] = [x - cx, y - cy];
          const inside = r * r - dx * dx - dy * dy;
          if (inside < 0) continue;
          const across = ((b[0] - a[0]) * dy - (b[1] - a[1]) * dx) / length / r;
          this.put(x, y, { depth: cz + Math.sqrt(inside), nx: dx / r, ny: dy / r, skin, part, along, across, t: i / (spine.length - 1) });
        }
      }
    });
    return this;
  }

  paint(canvas = new Canvas(this.width, this.height)) {
    this.hits.forEach((hit, at) => {
      const [x, y] = [at % this.width, Math.floor(at / this.width)];
      const hidden = AROUND.some(([dx, dy]) => {
        const front = x + dx >= 0 && x + dx < this.width ? this.hits[(y + dy) * this.width + x + dx] : null;
        return front && front.depth - hit.depth > (front.part === hit.part ? 4 : 1.5);
      });
      const { ramp, base = 0.42, gain = 0.52, dim = 0, mark } = hit.skin;
      const light = lambert(hit.nx * 0.95, hit.ny * 0.95);
      const marked = hidden ? 'ink' : mark?.(hit, x, y, light);
      canvas.set(x, y, typeof marked === 'string' ? marked : tone(ramp, base + light * gain - dim + (marked ?? 0)));
    });
    return canvas;
  }
}

/** 정해 둔 자리에 점을 찍되, 이미 그 색들 가운데 하나인 칸에만 찍는다. */
function dot(canvas, spots, onto) {
  const allowed = onto.map(colorIndex);
  for (const [x, y, color] of spots) if (allowed.includes(canvas.get(x, y))) canvas.set(x, y, color);
  return canvas;
}

// 공허 방울
const DROP_SKIN = { ramp: ['ink2', 'plum0', 'plum0', 'plum1', 'plum2', 'plum3'], base: 0.3, gain: 0.62 };
const DROP = { Y: 'gold3', y: 'gold2', o: 'gold1', k: 'ink', w: 'paper3', W: 'paper1', m: 'ink2', p: 'plum3', b: 'blue5' };
/** 안쪽으로 처진 눈꼬리. 세로로 찢어진 눈동자가 왼쪽을 노려본다. */
const dropEyes = [
  sprite(['Yy...', 'YYYy.', 'YkYYy', 'YkYYy', 'ykYYo', '.ooo.'], DROP),
  sprite(['....yY', '..yYYY', 'yYYkYY', 'YYYkYY', 'oYYkYy', '.oooo.'], DROP),
];
const dropMaw = sprite(['w.w..w.w.', 'kwkwwkwkw', '.kkkkkkk.', '..W.W.W..'], DROP);
const dropStar = sprite(['.p.', 'pbp', '.p.'], DROP);
/** 몸속에 비치는 별. 방울이 눌려도 같은 자리에서 빛난다. */
const DROP_STARS = [
  [21, 14, 'blue5'], [24, 18, 'plum3'], [19, 22, 'gold3'], [11, 23, 'plum3'], [23, 22, 'plum2'], [14, 12, 'plum3'],
  [17, 9, 'blue5'], [8, 21, 'plum2'], [25, 15, 'plum2'], [16, 24, 'blue5'],
];

function dropFrame(k) {
  const clay = new Clay(32, 28);
  const [cy, rx, ry] = k ? [18, 12.5, 8.4] : [16.4, 11, 10];
  const tip = k
    ? [[25, 6, 0, 0.9], [22.5, 6.5, 0, 2.2], [19, 9.5, 0, 4.6], [16.5, 14, 0, 7]]
    : [[22.5, 1.6, 0, 0.9], [21, 3.6, 0, 2], [18, 7.5, 0, 4.6], [16, 12, 0, 7.6]];
  clay.tube(tip, DROP_SKIN, 1).ball([15.5, cy, 0], [rx, ry], DROP_SKIN, 1);
  const canvas = clay.paint();
  dot(canvas, DROP_STARS.map(([x, y, color]) => [x, y + k, color]), ['ink2', 'plum0', 'plum1']);
  canvas.blit(dropStar, 20, 16 + k).set(9, 11 + k * 3, 'blue5').set(10, 10 + k * 3, 'blue5').set(8, 12 + k * 3, 'plum3');
  canvas.blit(dropEyes[0], 5, 13 + k * 2).blit(dropEyes[1], 12, 13 + k * 2).blit(dropMaw, 6, 20 + k * 2);
  // 몸에서 떨어져 나와 곁을 맴도는 작은 방울.
  const mote = k ? [[28, 12], [3, 9]] : [[27, 9], [3, 12]];
  for (const [x, y] of mote) canvas.rect(x, y, 2, 2, 'plum1').set(x, y, 'plum3');
  return edge(canvas);
}
const voidDrop = [dropFrame(0), dropFrame(1)];

// 외계인 정찰병
const SCOUT = {
  R: 'blue4', r: 'blue3', w: 'paper3', g: 'blue1', G: 'blue2',
  J: 'jade3', j: 'jade2', d: 'jade1', e: 'ink', p: 'blue5',
  S: 'paper1', s: 'stone3', t: 'stone2', T: 'stone1', k: 'ink3', y: 'gold2', Y: 'gold3', o: 'gold1',
  C: 'plum3', c: 'plum2', q: 'plum0', Q: 'plum1',
};
const scout = (rows) => sprite(rows, SCOUT);
const SCOUT_SKIN = { ramp: ['jade1', 'jade2', 'jade2', 'jade3', 'jade3', 'blue5'], base: 0.4, gain: 0.56 };
/** 바깥 눈꼬리가 치켜 올라간 검은 눈. */
const scoutEyes = [
  scout(['eee...', 'epeee.', 'eeeeee', '.eeeee', '...ee.']),
  scout(['...eee', '.epeee', 'eeeeee', 'eeeee.', '.ee...']),
];
/** 이마의 셋째 눈. 둘째 장에서는 감는다. */
const scoutBrow = [scout(['.e.', 'epe', 'eee', '.e.']), scout(['...', 'ddd', '...', '...'])];

/** 둥근 유리 투구 속의 큰 머리. 유리의 왼쪽 위에 빛이 맺힌다. */
function scoutHead(blink) {
  const canvas = new Canvas(24, 27);
  const [cx, cy, radius] = [12, 15, 11];
  for (let y = 0; y < 27; y++) {
    for (let x = 0; x < 24; x++) {
      const [dx, dy] = [x - cx, y - cy];
      const far = Math.hypot(dx, dy);
      if (far > radius + 0.4) continue;
      const lit = dx + dy < 0;
      canvas.set(x, y, far > radius - 0.9 ? (lit ? 'blue4' : 'blue3') : !lit && far > radius - 2.6 ? 'blue2' : 'blue1');
    }
  }
  new Clay(24, 27).ball([11, 13.5, 0], [8.4, 6.8], SCOUT_SKIN, 1).ball([10, 18.5, 0], [5.6, 4.8], SCOUT_SKIN, 1).paint(canvas);
  canvas.blit(scoutEyes[0], 3, 13).blit(scoutEyes[1], 11, 13).blit(scoutBrow[blink], 8, 7);
  // 치켜뜬 눈두덩과 꾹 다문 입.
  canvas.line(2, 12, 6, 13, 'jade1').line(13, 13, 17, 12, 'jade1').line(7, 21, 11, 21, 'jade1').set(6, 22, 'jade1').set(12, 22, 'jade1');
  // 유리에 맺힌 빛.
  for (const [x, y] of [[4, 9], [5, 8], [5, 7], [6, 6], [7, 5], [8, 5], [16, 23], [17, 22]]) canvas.set(x, y, 'paper3');
  canvas.set(4, 11, 'blue5').set(10, 4, 'blue5');
  // 끝이 빛나는 더듬이.
  canvas.line(7, 5, 4, 1, 'stone2').line(17, 5, 20, 1, 'stone2');
  return canvas.rect(3, 0, 2, 2, 'gold2').set(3, 0, 'gold3').rect(20, 0, 2, 2, 'gold2').set(20, 0, 'gold3');
}

const scoutBody = [
  scout([
    '.............ksssttttTTTTk..........',
    '..........YSSSSsyyYYyottCCCCc.......',
    '.........SSSSsSSssyYYottcCCCCccc....',
    '.........sSSstSsspyyottTcCCCQcccQ...',
    '.......JjjStt.SsssttttTcCCccQcccQq..',
    '....JJJjjdt...SssstttTTcCcccQcccQq..',
    '....Jjd.......yYyooooocCcccccQcccqq.',
    '..............SssttkTTTcCccccQcccqq.',
    '..............SSsstkTTTccccccQccqq..',
    '.............SSss.sttTT.ccccccQcqq..',
    '.............Sss...ttTT.ccccccQcq...',
    '............SSs....ttT..ccccccQcq...',
    '...........yYyo....tTT...ccccccqq...',
    '...........SSs.....yYo...cc.ccqq....',
    '...........Sst.....tTT...q..cq......',
    '..........TTtk....TTTk..............',
    '........TTTttk...TTTttk.............',
  ]),
  scout([
    '.............ksssttttTTTTk..........',
    '..........YSSSSsyyYYyottCCCCc.......',
    '.........SSSSsSSssyYYottcCCCCcccc...',
    '.........sSSstSsspyyottTcCCCQcccQc..',
    '.......JjjStt.SsssttttTcCCccQcccQcq.',
    '....JJJjjdt...SssstttTTcCcccQcccQcqq',
    '....Jjd.......yYyooooocCcccccQcccQqq',
    '..............SssttkTTTcCccccQcccQq.',
    '..............SSsstkTTTccccccQcccqq.',
    '.............SSss.sttTT.ccccccQccq..',
    '............SSss...ttTT.ccccccQcqq..',
    '...........SSs.....ttT...cccccQcq...',
    '..........yYyo.....tTT...cccccqq....',
    '..........SSs......yYo....cc.cq.....',
    '..........Sst......tTT....q..q......',
    '.........TTtk.....TTTk..............',
    '.......TTTttk....TTTttk.............',
  ]),
];
/** 끝에 푸른 수정을 물린 창. */
const scoutLance = scout([
  '..p..', '.pwp.', '.pwp.', 'ypwpy', 'ypwpy', 'y.p.y', '.yoy.', '..s..',
  ...Array.from({ length: 34 }, (_, i) => (i % 9 === 4 ? '.yoo.' : i % 2 ? '..t..' : '..T..')),
]);
const alienScout = [0, 1].map((k) =>
  assemble(36, 44, [scoutHead(k), 7, 1 + k], [scoutBody[k], 0, 26], [scoutLance, 2, 2 - k]));

// 외계 포식자
const STALKER_SKIN = { ramp: ['plum0', 'red0', 'red0', 'red1', 'red1', 'rose'], base: 0.4, gain: 0.56 };
const BONE = { ramp: ['stone2', 'stone3', 'paper1', 'paper3', 'paper3'], thin: true, halo: true };

/** 누운 초승달 머리. 앞으로 기울었고, 아래쪽 테를 따라 눈이 줄 하나로 이어져 있다. */
function stalkerCrest(canvas, [ox, oy]) {
  const [sin, cos] = [Math.sin(-0.2), Math.cos(-0.2)];
  for (let y = 0; y < canvas.height; y++) {
    for (let x = 0; x < canvas.width; x++) {
      const [px, py] = [(x - ox) * cos - (y - oy) * sin, (x - ox) * sin + (y - oy) * cos];
      const [outer, inner] = [Math.hypot(px, py + 11), Math.hypot(px + 1, py + 18.5)];
      if (outer > 19 || inner < 20.5) continue;
      const band = outer > 15.4 && outer < 17.3 && px < 9 && px > -15;
      const color = band ? (Math.abs(px + 3) % 7 < 1.2 ? 'paper3' : 'jade3')
        : inner < 21.6 ? 'paper2' : inner < 22.7 ? 'rose' : outer > 17.6 ? 'red0' : 'red1';
      canvas.set(x, y, color);
    }
  }
  // 앞쪽 테 밑에 돋은 이빨.
  for (let i = 0; i < 7; i++) {
    const [px, py] = [-19 * Math.sin(0.3 + i * 0.1), -11 + 19 * Math.cos(0.3 + i * 0.1)];
    const [x, y] = [Math.round(ox + px * cos + py * sin), Math.round(oy - px * sin + py * cos)];
    canvas.rect(x, y + 1, 1, i % 2 ? 2 : 3, 'paper3');
  }
  return canvas;
}

function stalkerFrame(k) {
  const canvas = new Canvas(52, 40);
  const clay = new Clay(52, 40);
  const far = { ...STALKER_SKIN, dim: 0.24 };
  /** 무릎에서 꺾이는 다리. 엉덩이, 무릎, 발끝. */
  const leg = ([hx, hy], [kx, ky], [fx, fy], skin, z) => {
    clay.tube([[hx, hy, z, 2.1], [kx, ky, z, 1.6]], skin).tube([[kx, ky, z, 1.6], [fx, fy, z, 0.8]], skin);
  };
  const stride = k ? 2 : 0;
  leg([31, 24], [29 - stride, 30], [32 - stride * 1.5, 38], far, -90);
  leg([40, 22], [45 + stride, 28], [44 + stride * 1.5, 38], far, -90);
  clay.tube([[23, 22 + k, -80, 2.2], [16, 23 + k, -80, 1.8]], far);
  // 마디진 배와 치켜든 꼬리. 앞마디가 뒷마디를 덮는다.
  const plates = [[24.5, 19.5, 6.4], [30.5, 19, 6.8], [36.5, 18, 6.2], [41.5, 16, 5.2], [45.5, 12.5, 3.8]];
  plates.forEach(([x, y, r], i) => clay.ball([x, y + k, -i * 10], [r, r * 0.94], STALKER_SKIN));
  clay.tube([[46, 11 + k, -50, 2.6], [49, 7 + k, -50, 2], [48.5, 3.5 + k, -50, 1.4]], STALKER_SKIN);
  clay.tube([[23, 21 + k, 6, 4.6], [20, 16 + k, 6, 3.8], [19, 12, 6, 3.2]], STALKER_SKIN);
  leg([27, 24], [23 + stride, 30], [25 + stride * 1.5, 38], STALKER_SKIN, 20);
  leg([36, 24], [41 - stride, 29], [39 - stride * 1.5, 38], STALKER_SKIN, 20);
  clay.tube([[21, 23 + k, 30, 2.6], [12, 21 + k, 30, 2.1]], STALKER_SKIN);

  strand(canvas, [[16, 23 + k], [11, 25 + k], [9, 31], [12, 37]], 2.2, { ...BONE, dim: 0.14 });
  clay.paint(canvas);
  // 등줄기의 가시와 꼬리의 침.
  for (const [x, y, r] of plates.slice(1)) canvas.line(x, y - r + k, x + 2, y - r - 3 + k, 'paper2').set(x + 1, y - r + k, 'rose');
  strand(canvas, [[48.5, 3.5 + k], [46.5, 1.5 + k], [43, 2 + k]], 1.3, BONE);
  for (const [x, y] of k ? [[32, 38], [28, 38], [35, 38], [47, 38]] : [[32, 38], [25, 38], [39, 38], [44, 38]]) canvas.set(x, y, 'paper2');

  stalkerCrest(canvas, [19, 9]);
  // 앞쪽 낫.
  strand(canvas, k ? [[12, 22], [6, 22], [2, 27], [3, 34], [7, 38]] : [[12, 21], [5, 23], [2, 29], [4, 36], [9, 38]], 2.8, BONE);
  return edge(canvas);
}
const voidStalker = [stalkerFrame(0), stalkerFrame(1)];

// 우주에서 온 색
/** 스러지는 가장자리부터 하얗게 타는 속까지. 분홍, 옥, 금. */
const HUES = [
  ['plum1', 'plum2', 'plum3', 'rose', 'rose', 'paper2', 'paper3'],
  ['jade1', 'jade2', 'jade2', 'jade3', 'jade3', 'blue5', 'paper3'],
  ['gold1', 'gold1', 'gold2', 'gold2', 'gold3', 'gold3', 'paper3'],
];
/** 빛 한가운데의 빈자리. 아무것도 비치지 않는다. */
const HOLLOW = sprite([
  '...kk..', '..kkk..', '.kkkkq.', '.kkkkq.', 'kkkkkkq', 'kkkkkkq', 'kkkkkkq', 'kkkkkkq', '.kkkkkq', '.kkkkq.', '..kkkq.', '..kkq..', '...q...',
], { k: 'ink', q: 'plum2' });
/** 한쪽으로 휘감기며 뻗는 빛 갈래들 [뻗는 방향(바퀴), 길이, 굵기, 휘감는 정도, 둘째 장에서 더 휘는 정도]. */
const ARMS = [
  [0.52, 21, 7, 0.12, 0], [0.62, 23.5, 7.4, 0.11, 0.025], [0.72, 26, 7.8, 0.11, 0], [0.82, 24, 7.6, 0.13, 0.025],
  [0.92, 22, 7.2, 0.12, 0], [0.03, 21.5, 7, 0.13, 0.03], [0.14, 19, 7, 0.12, 0], [0.25, 18, 7.2, 0.12, 0.03],
  [0.36, 19, 7, 0.12, 0], [0.44, 20, 6.6, 0.12, 0.03],
];
/** 갈래마다의 빛깔. 장면이 바뀌면 옥과 금이 자리를 바꾸고 분홍은 그대로 탄다. */
const GLOW = [[0, 1, 2, 0, 1, 2, 0, 1, 2, 1], [0, 2, 1, 0, 2, 1, 0, 2, 1, 2]];

/** 칸마다 가장 밝은 갈래의 빛깔이 된다. 속은 두 장이 같고 갈래의 끝만 일렁인다. */
function strangeLight(turn) {
  const canvas = new Canvas(48, 48);
  const [cx, cy] = [23, 27];
  const polar = (angle, far) => [cx + Math.cos(angle * 2 * Math.PI) * far, cy + Math.sin(angle * 2 * Math.PI) * far * 0.94];
  const tongues = ARMS.map(([angle, far, thick, curl, more]) => [polar(angle, 3), polar(angle, far * 0.72), polar(angle + curl + turn * more, far), thick]);
  for (let y = 1; y < 47; y++) {
    for (let x = 1; x < 47; x++) {
      let [best, hue, sum] = [0, 0, 0];
      tongues.forEach(([[ax, ay], [bx, by], [ex, ey], thick], i) => {
        let glow = 0;
        for (let t = 0; t <= 1; t += 0.02) {
          const [a, b, c] = [(1 - t) ** 2, 2 * t * (1 - t), t * t];
          const radius = thick * (1 - t) ** 0.9 + 0.6;
          const off = Math.hypot(x - a * ax - b * bx - c * ex, y - a * ay - b * by - c * ey) / radius;
          if (off < 1) glow = Math.max(glow, (1 - off) * (1.1 - t * 0.6));
        }
        sum += glow;
        if (glow > best) [best, hue] = [glow, GLOW[turn][i]];
      });
      if (best > 0) canvas.set(x, y, HUES[hue][Math.min(6, Math.floor((best * 0.6 + sum * 0.2) * 7))]);
    }
  }
  // 갈래 끝에서 떨어져 나가는 불티.
  ARMS.forEach(([angle, far, , curl, more], i) => {
    const [x, y] = polar(angle + curl * 1.5 + turn * (more + 0.03), far + 1.5 + ((i * 7 + turn * 3) % 4));
    if (i % 2 === turn) canvas.set(Math.round(x), Math.round(y), HUES[GLOW[turn][i]][4]);
  });
  return canvas.blit(HOLLOW, cx - 3, cy - 6).outline('plum0');
}
const strangeColor = [strangeLight(0), strangeLight(1)];

// 미고
const MIGO = {
  h: 'paper2', r: 'rose', d: 'plum2', k: 'ink', w: 'paper3',
  s: 'stone3', S: 'stone2', T: 'stone1', J: 'jade3', j: 'jade2', G: 'blue5', y: 'gold2', o: 'gold1',
};
const MIGO_SHELL = { ramp: ['plum0', 'plum1', 'plum2', 'rose', 'rose', 'paper2'], base: 0.44, gain: 0.54 };
const MIGO_STALK = { ramp: ['stone2', 'stone3', 'paper1', 'paper3', 'paper3'], base: 0.28, gain: 0.5 };
/** 주름진 갓. 골마다 그늘이 지고 가운데가 갈라졌다. 갓이 lift만큼 떠도 골은 갓을 따라간다. */
const migoCap = (lift) => ({
  ...MIGO_STALK,
  base: 0.5,
  mark: ({ nx, ny }, x, y) => {
    const furrow = Math.sin((y - lift) * 1.25 + Math.sin(x * 0.65) * 2.3) > 0.66;
    return furrow || (nx > -0.12 && nx < 0 && ny < 0.2) ? 'plum2' : undefined;
  },
});
/** 왼쪽으로 벌린 집게. 안쪽 날에 이가 섰다. 둘째 것은 다문 모습이다. */
const migoClaws = [
  inked([
    '.hh.......hhhhhh....',
    'hrrhhhhhhhrrrrrrhh..',
    '.drrrrrrrrrrrrrrrrh.',
    '..ddrrrrwrwrrrrrrrrh',
    '....dddd....rrrrrrrd',
    '..............rrrrrd',
    '...............rrrrd',
    '................rrrd',
    '...............rrrrd',
    '.............wrrrrrd',
    '....hhhh...wrrrrrrd.',
    '..hhrrrrhwrrrrrrrd..',
    '.hrrrrrrrrrrrrrdd...',
    'hrrddddddddddd......',
    '.dd.................',
  ], MIGO),
  inked([
    '..........hhhhhh....',
    '....hhhhhhrrrrrrhh..',
    '.hhhrrrrrrrrrrrrrrh.',
    'hrrrrrrrwrwrrrrrrrrh',
    '.dddddkkkkkkrrrrrrrd',
    '.hhhhhhhwrwrrrrrrrrd',
    'hrrrrrrrrrrrrrrrrrd.',
    '.dddrrrrrrrrrrrrdd..',
    '....dddddddddddd....',
  ], MIGO),
];
const migoSmallClaws = [
  inked([
    '.h....hhhh..',
    'hrhhhhrrrrh.',
    '.drrrwrrrrrh',
    '..ddd..rrrrd',
    '.........rrd',
    '.......wrrrd',
    '..hhhhwrrrd.',
    '.hrrrrrrdd..',
    'hrdddddd....',
  ], MIGO),
  inked(['......hhhh..', '.hhhhhrrrrh.', 'hrrrrwrrrrrh', '.dddkkkrrrrd', 'hrrrrrrrrrd.', '.dddddddd...'], MIGO),
];
/** 뇌를 담아 나르는 통. 유리창으로 옥빛이 샌다. */
const migoJar = inked(['.yyyyy.', 'yoooooy', 'sSSSSST', 'sJGJjST', 'sJJjjST', 'sjJjjST', 'sSSSSST', 'yoooooy', '.ooooo.'], MIGO);
const MIGO_WING = { rib: 'blue5', skin: ['blue5', 'blue4', 'blue4', 'blue3', 'blue3', 'blue2'], sag: 0.22 };

function migoFrame(k) {
  const canvas = new Canvas(52, 48);
  const beat = k ? 7 : 0;
  const left = [[2, 2 + beat], [1, 11 + beat], [3, 19 + beat * 0.7], [9, 24 + beat * 0.5], [15, 26 + beat * 0.3]];
  const right = left.map(([x, y]) => [51 - x, y]);
  membrane(membrane(canvas, [23, 24 - k], left, MIGO_WING), [29, 24 - k], right, MIGO_WING).outline('ink');

  const clay = new Clay(52, 48);
  const lift = -k;
  const limb = { ...MIGO_SHELL, dim: 0.14 };
  // 가는 다리가 먼저, 그 위로 마디진 배가 온다.
  clay.tube([[24, 34 + lift, -80, 1.4], [18, 38 + lift, -80, 1.2]], limb).tube([[18, 38 + lift, -80, 1.2], [20 + k, 46, -80, 0.7]], limb);
  clay.tube([[27, 39 + lift, -80, 1.4], [23, 43 + lift, -80, 1.2]], limb).tube([[23, 43 + lift, -80, 1.2], [26 + k, 46.4, -80, 0.7]], limb);
  clay.tube([[33, 33 + lift, -80, 1.4], [40, 36 + lift, -80, 1.2]], limb).tube([[40, 36 + lift, -80, 1.2], [39 - k, 43, -80, 0.7]], limb);
  clay.tube([[31, 27 + lift, -70, 2.2], [39, 31 + lift, -70, 1.8], [43, 28.5 + lift, -70, 1.6]], limb);
  const plates = [[26, 27, 8], [27.5, 33.5, 6.6], [29.5, 38.5, 5.4], [32.5, 42, 4.2], [36, 44, 3], [39.5, 43.6, 2.1], [42, 41.6, 1.5]];
  plates.forEach(([x, y, r], i) => clay.ball([x, y + lift, -i * 10], [r, r * 0.88], MIGO_SHELL));
  // 목과 갓.
  clay.tube([[25, 23 + lift, 5, 3.2], [25, 18 + lift, 5, 3.8]], MIGO_STALK);
  clay.ball([25, 12 + lift, 10], [11.5, 8], migoCap(lift));
  // 앞으로 뻗은 큰 팔과 통을 든 작은 팔.
  clay.tube([[20, 27 + lift, 20, 2.5], [15, 31 + lift, 20, 2.2], [12, 29 + lift, 20, 2]], MIGO_SHELL);
  clay.tube([[23, 31 + lift, 20, 1.7], [20, 35 + lift, 20, 1.4]], MIGO_SHELL);
  clay.paint(canvas);

  // 갓 밑의 주름살이 옥빛으로 새어 나온다.
  for (let x = 16; x <= 34; x++) canvas.set(x, 19 + lift, x % 3 ? 'jade3' : 'ink2').set(x, 20 + lift, x % 3 === 1 ? 'jade2' : 'ink2');
  canvas.set(16, 20 + lift, 0).set(34, 20 + lift, 0);
  // 끝이 빛나는 더듬이.
  for (const [x0, x1, y1] of [[15, 10, 5], [18, 14, 2], [22, 20, 1], [27, 28, 1], [31, 34, 2], [35, 40, 5]]) {
    canvas.line(x0, 7 + lift, x1, y1 + 1, 'stone3').set(x1, y1, 'jade3');
  }
  // 등딱지 가운데로 내려가는 돌기.
  for (const [x, y] of [[23, 23], [24, 30], [26, 35]]) canvas.set(x, y + lift, 'paper3').set(x + 1, y + lift, 'paper2');
  canvas.blit(migoSmallClaws[k].flipX(), 38, 21 + lift + k * 2).blit(migoJar, 15, 35 + lift).blit(migoClaws[k], 0, 19 + lift + k * 4);
  return edge(canvas);
}
const miGo = [migoFrame(0), migoFrame(1)];

// 라후
const RAHU = { k: 'ink', y: 'gold3', Y: 'gold2', o: 'gold1', w: 'paper3', r: 'red2' };
const RAHU_SKIN = { ramp: ['ink', 'ink2', 'ink2', 'plum0', 'ink3', 'ink3', 'stone1'], base: 0.34, gain: 0.52 };
const RAHU_HORN = { ramp: ['ink2', 'ink3', 'stone1', 'stone2', 'stone3', 'paper1'], base: 0.42, gain: 0.6 };
const RAHU_BROW = { ramp: ['ink', 'ink2', 'ink3', 'ink3', 'stone1', 'stone2'], base: 0.46, gain: 0.56 };

const inEllipse = (x, y, [cx, cy, rx, ry]) => ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1;

/** 일식의 테. 불꽃이 바깥으로 튄다. */
function corona(canvas, [cx, cy], radius, turn) {
  for (let y = 1; y < canvas.height - 1; y++) {
    for (let x = 1; x < canvas.width - 1; x++) {
      const angle = Math.atan2(y - cy, x - cx);
      const flare = Math.abs(Math.sin(angle * 6.5 + turn * 1.1)) ** 9 * 4 + Math.abs(Math.sin(angle * 4.5 + 1 - turn * 0.9)) ** 12 * 2;
      const out = Math.hypot(x - cx, y - cy) - radius;
      if (out > 1.4 + flare) continue;
      const band = [[3.6, 'red1'], [2.6, 'red2'], [1.6, 'gold1'], [0.6, 'gold2'], [-0.9, 'gold3'], [-1.9, 'gold1'], [-3, 'red0']];
      canvas.set(x, y, band.find(([from]) => out > from)?.[1] ?? 'ink');
    }
  }
  return canvas;
}

/** 뿌리에서 끝으로 좁아지는 엄니. reach가 음수면 위로 솟는다. 끝이 앞으로 휜다. */
function fang(canvas, x, y, width, reach) {
  const [length, way] = [Math.abs(reach), Math.sign(reach)];
  const row = (i) => {
    const span = Math.max(1, Math.round(width * (1 - i / length) ** 0.75));
    return [x + Math.round((width - span) * 0.25), span];
  };
  for (let i = 0; i < length; i++) canvas.rect(row(i)[0] - 1, y + i * way, row(i)[1] + 2, 1, 'ink');
  canvas.set(row(length - 1)[0], y + length * way, 'ink');
  for (let i = 0; i < length; i++) {
    const [left, span] = row(i);
    canvas.rect(left, y + i * way, span, 1, 'paper3');
    if (span > 2) canvas.set(left + span - 1, y + i * way, 'paper1');
    if (i === 0 && span > 1) canvas.rect(left, y, span, 1, 'paper1');
  }
}

/** 눈꼬리가 치켜 올라간 불타는 눈. 왼쪽 눈이고 오른쪽은 뒤집어 쓴다. */
const rahuEye = sprite([
  'kk..........',
  'kYYkk.......',
  'kwYYYYkk....',
  '.kwwyYYYYkk.',
  '..kowwyYYYok',
  '...kkoyyyook',
  '.....kkkkkk.',
], RAHU);

/** 이마 한가운데에 박힌 금테. */
const rahuCrest = sprite(['..y..', '.yYy.', 'yYrYy', '.oYo.', '..o..'], RAHU);

function rahuFrame(turn, drop) {
  const mouth = [20.5, 38.5 + drop, 15, 10.5];
  const [sun, bite] = [[18.5, 37.5 + drop, 9.6, 9.6], [28.5, 34 + drop, 6.4, 6.4]];
  const clay = new Clay(68, 56);
  // 뒤로 젖힌 뿔과 귀.
  clay.tube([[42, 9, -30, 3.4], [47, 3.5, -30, 2.6], [55, 2, -30, 1.6], [62, 5, -30, 0.7]], RAHU_HORN);
  clay.tube([[27, 7, -30, 3], [28, 2.5, -30, 2.2], [33, 1.5, -30, 1.3], [38, 3.5, -30, 0.6]], RAHU_HORN);
  clay.tube([[48, 17, -20, 3.6], [55, 13, -20, 2.6], [60, 15, -20, 1.2]], RAHU_SKIN);
  clay.ball([33.5, 21.5, 0], [19, 17.5], RAHU_SKIN, 1).ball([22, 38.5 + drop, 0], [18.5, 14], RAHU_SKIN, 1).ball([18, 24, 4], [14, 8.5], RAHU_SKIN, 1);
  // 눈 위로 불거진 눈두덩. 미간으로 몰려 내려온다.
  clay.tube([[5, 15.5, 30, 1.2], [11, 16, 30, 2.1], [17.5, 20, 30, 1.8]], RAHU_BROW);
  clay.tube([[21.5, 20, 30, 1.8], [29, 15, 30, 2.3], [39, 12.5, 30, 1.4]], RAHU_BROW);
  const head = clay.paint();
  for (let y = 1; y < 55; y++) {
    for (let x = 1; x < 67; x++) {
      if (!inEllipse(x, y, mouth)) continue;
      const heat = Math.hypot(x - sun[0], y - sun[1]);
      head.set(x, y, heat < 11.5 ? 'red1' : heat < 14 ? 'red0' : 'ink');
      if (inEllipse(x, y, sun) && !inEllipse(x, y, bite)) {
        const core = Math.hypot(x - sun[0] + 2, y - sun[1] + 2);
        const ray = Math.abs(Math.sin(Math.atan2(y - sun[1], x - sun[0]) * 6 + turn)) > 0.8;
        head.set(x, y, core < 4 ? 'paper3' : core < 7 ? 'gold3' : core < 9.4 || ray ? 'gold2' : 'red2');
      }
    }
  }
  // 콧등의 주름과 콧구멍, 뺨에 갈라진 금.
  head.line(6, 21, 9, 22, 'ink').line(13, 23, 16, 23, 'ink').line(18, 22, 20, 26, 'ink').line(22, 22, 21, 26, 'ink');
  head.rect(5, 24, 2, 2, 'ink').set(5, 23, 'ink3').rect(10, 25, 2, 2, 'ink').set(10, 24, 'ink3');
  head.line(41, 28, 44, 31, 'red0').line(44, 31, 43, 35, 'red0').set(44, 31, 'red2').line(38, 44, 41, 46, 'red0').set(39, 45, 'red2');
  head.blit(rahuCrest, 17, 9).blit(rahuEye, 6, 17).blit(rahuEye.flipX(), 22, 15);
  // 윗입술과 아랫입술의 잇몸.
  const lip = (x, way) => mouth[1] + way * mouth[3] * Math.sqrt(Math.max(0, 1 - ((x - mouth[0]) / mouth[2]) ** 2));
  for (let x = 7; x <= 34; x++) head.set(x, Math.round(lip(x, -1)), 'stone1').set(x, Math.round(lip(x, 1)), 'ink3');
  for (const [x, width, reach] of [[8, 4, 9], [13, 3, 5], [17, 3, 4], [21, 3, 5], [25, 3, 4], [29, 4, 8]]) fang(head, x, Math.round(lip(x + 1, -1)) + 1, width, reach);
  for (const [x, width, reach] of [[10, 4, -7], [15, 3, -4], [19, 3, -3], [23, 3, -4], [27, 4, -6]]) fang(head, x, Math.round(lip(x + 1, 1)) - 1, width, reach);
  return corona(new Canvas(68, 56), [38, 27], 22, turn).blit(head.outline('ink')).outline('ink');
}
const rahu = [rahuFrame(0, 0), rahuFrame(1, 1)];

// 이름 없는 날개
const WING = {
  k: 'ink', K: 'ink2', i: 'ink3', s: 'stone1', S: 'stone2', T: 'stone3', P: 'paper1', W: 'paper3',
  r: 'red0', R: 'red1', o: 'red2', p: 'rose', y: 'wood4', Y: 'wood5', u: 'wood2',
};
const WING_SKIN = { ramp: ['ink2', 'ink3', 'ink3', 'stone1', 'stone2', 'stone3'], base: 0.4, gain: 0.56 };
/** 갈비뼈가 드러난 가슴. */
const WING_CHEST = { ...WING_SKIN, mark: ({ ny }, x, y) => (ny > -0.5 && (x * 0.6 + y) % 3 < 1 ? -0.2 : 0) };
/** 눈이 있을 자리가 비어 있고 입만 벌어진 머리. */
const wingSkull = [
  '...........TTTTT....',
  '........TTPPPPTSSs..',
  '.....TTTPPTTTTSSSSs.',
  '..TTTPPPTTTSSkkkSSss',
  'TTPPPTTTSSSSkkkkksSs',
  'TPTTTSSSSsssskkkssSi',
  '.SWsWSWsWsssssssiSsi',
];
const wingHeads = [
  inked([
    ...wingSkull,
    '.kWkWkWkWkWrrrssSsii',
    '..W.W.W.WkWrRRrsSsii',
    '..W...W...rRRRRsSsi.',
    '.........rRRoRRsSsi.',
    '........rRRooRRsssi.',
    '..W...W.rRoooRssSi..',
    '..W.W.WkWrRRRssSsi..',
    '.kWkWkWkWkWrsssSii..',
    '.sSSsSSsSSsssSSii...',
    '..sSSSSSSSSSSsii....',
    '....ssssssssii......',
  ], WING),
  inked([
    ...wingSkull,
    '.kWkWkWkWkWrrsssSsii',
    '.kWkWkWkWkWrssSSsii.',
    '.sSSsSSsSSsssSSii...',
    '..sSSSSSSSSSsii.....',
    '....ssssssii........',
  ], WING),
];
/** 움켜쥐려 벌린 발톱. */
const wingTalon = inked(['.uy..', 'uyYy.', 'yY.yY', 'Y..y.', 'W..W.'], WING);
const NEAR_WING = { rib: 'paper1', skin: ['plum3', 'plum2', 'plum2', 'plum1', 'plum1', 'plum0'], sag: 0.2 };
const FAR_WING = { rib: 'stone2', skin: ['plum1', 'plum1', 'plum0', 'plum0', 'ink2'], sag: 0.2 };

/** root를 축으로 돌린다. 날개를 치는 데 쓴다. */
const swing = (points, [rx, ry], angle) =>
  points.map(([x, y]) => [
    rx + (x - rx) * Math.cos(angle) - (y - ry) * Math.sin(angle),
    ry + (x - rx) * Math.sin(angle) + (y - ry) * Math.cos(angle),
  ]);

function wingFrame(k) {
  const canvas = new Canvas(60, 48);
  const [nearRoot, farRoot] = [[34, 21], [28, 21]];
  // 어깨에서 손목까지 솟은 팔뼈, 손목에서 갈라지는 손가락뼈.
  const near = swing([[42, 5], [57, 1], [58, 13], [55, 25], [46, 31]], nearRoot, k ? 0.44 : 0);
  const far = swing([[19, 5], [6, 1], [1, 8], [2, 16], [13, 19]], farRoot, k ? -0.36 : 0);
  const bone = { ...WING_SKIN, base: 0.56 };
  /** 날개 한 장. 막을 치고 팔뼈와 손목의 갈고리를 얹는다. */
  const wing = (root, [wrist, ...tips], look, dim) => {
    const sheet = membrane(new Canvas(60, 48), wrist, [...tips, root], look);
    new Clay(60, 48).tube([[...root, 0, 2.6], [...wrist, 0, 1.8]], { ...bone, dim }).paint(sheet);
    for (const [x, y] of tips.slice(0, 3)) sheet.set(Math.round(x), Math.round(y), look.rib);
    const hook = wrist[0] < root[0] ? -1 : 1;
    sheet.line(wrist[0], wrist[1], wrist[0] - hook * 2, wrist[1] - 3, 'paper2');
    return sheet.outline('ink');
  };
  canvas.blit(wing(farRoot, far, FAR_WING, 0.22));

  const clay = new Clay(60, 48);
  const dim = { ...WING_SKIN, dim: 0.14 };
  // 채찍 같은 꼬리와 늘어뜨린 다리.
  clay.tube([[45, 31, -40, 2.2], [52, 33, -40, 1.5], [57, 38 + k, -40, 1], [54, 45 - k, -40, 0.7]], dim);
  clay.tube([[41, 31, -30, 2.6], [36 + k, 37, -30, 1.9]], dim).tube([[36 + k, 37, -30, 1.9], [39 + k, 42, -30, 1.2]], dim);
  clay.ball([43, 31, -20], [5, 4.4], WING_SKIN).ball([38, 28.5, -10], [6, 5.2], WING_SKIN);
  clay.ball([31, 25, 0], [8, 7], WING_CHEST);
  clay.tube([[26, 24, 6, 3.8], [20, 22, 6, 3], [15, 24, 6, 2.8]], WING_SKIN);
  clay.tube([[44, 32, 10, 2.8], [42 - k, 38, 10, 2.1]], WING_SKIN).tube([[42 - k, 38, 10, 2.1], [47 - k, 42, 10, 1.3]], WING_SKIN);
  clay.paint(canvas);
  // 목덜미에서 허리까지 솟은 등뼈.
  for (const [x, y] of [[20, 18], [24, 18], [28, 17], [38, 22], [42, 25], [46, 28]]) canvas.set(x, y, 'paper1').set(x, y + 1, 'stone3');
  canvas.blit(wingTalon, 37 + k, 42).blit(wingTalon, 45 - k, 42);
  canvas.blit(wing(nearRoot, near, NEAR_WING, 0));
  canvas.blit(wingHeads[k], 0, 18);
  return edge(canvas);
}
const namelessWing = [wingFrame(0), wingFrame(1)];

// 밧줄 덩이
const ROPE = {
  s: 'stone1', S: 'stone2', T: 'stone3', P: 'paper1', i: 'ink3', k: 'ink', w: 'paper3', W: 'paper2',
  y: 'gold2', Y: 'gold3', o: 'gold1', r: 'red0', R: 'red1', e: 'red2',
};
const ROPE_RAMP = ['ink3', 'stone1', 'stone2', 'stone3', 'paper1'];

/** 늘 왼쪽을 보는 눈. 홍채가 크고 눈동자가 세로로 찢어졌다. */
const ropeEye = inked([
  '....TWWWWTT...',
  '..TWYYYYYwWT..',
  '.WYYyyyYYYwWT.',
  'WYYywkyyYYwwWT',
  'WYyykkyyYYwwWT',
  'WYyykkyyYYweWT',
  'WYyykkyyYYwwWT',
  'WoYykkyyYYeWTT',
  'WoYyykyyYwwWTT',
  '.WooyyyYwwWTT.',
  '..WoooywWTTT..',
  '....TTTTTT....',
], ROPE);
const ropeMidEye = inked(['..TWWWT..', '.WYYYwWT.', 'WYykyYwWT', 'WYykyYwWT', 'WoykyywWT', '.WoyywWT.', '..TTTTT..'], ROPE);
const ropeSmallEye = inked(['.PWWT.', 'WYyYwT', 'YykywT', 'yykywT', 'WyoWTT', '.TTTT.'], ROPE);
const ropeTinyEye = inked(['.WWT.', 'WykyT', 'WykyT', '.TTT.'], ROPE);
/** 옆으로 벌어진 나팔 입. */
const ropeTrumpet = inked([
  '..PT.......',
  '.PrrT......',
  'PrRRTS.....',
  'PrRkRTS....',
  'TrRkkRTSS..',
  'TrRkkRTSSss',
  'TrRkkRTSSss',
  'TrRkRTSSs..',
  'SrRRTSs....',
  '.SrrSs.....',
  '..Ss.......',
], ROPE);

const EGG = { x: 33, y: 28, rx: 17, ry: 19.5 };
/** 덩이를 비스듬히 감은 한 바퀴의 앞쪽. lift는 감은 높이다. */
const winding = (lift, sway) => {
  const half = Math.sqrt(1 - lift * lift);
  return [1, 0.9, 0.7, 0.45, 0.2, 0, -0.2, -0.45, -0.7, -0.9, -1].map((u, i) => {
    const [x, y] = [u * half, lift + (Math.sqrt(1 - u * u) * 0.28 - 0.14) * half + Math.sin(i * 1.7 + lift * 9 + sway) * 0.04];
    return [EGG.x + (x * 0.93 + y * 0.36) * EGG.rx, EGG.y + (y * 0.93 - x * 0.36) * EGG.ry];
  });
};

function ropeFrame(k) {
  const canvas = new Canvas(64, 56);
  const sway = k ? 1.4 : -0.8;
  const hemp = { ramp: ROPE_RAMP, twisted: true };
  const wound = { ...hemp, ball: EGG };
  const back = { ...hemp, dim: 0.14 };
  const end = { ...hemp, thin: true };
  // 풀려 나와 허공을 더듬는 밧줄 끝.
  strand(canvas, [[22, 13], [15, 10], [10, 5], [14 + sway, 2]], 2.6, end);
  strand(canvas, [[31, 9], [28, 4], [32, 1.8], [37 - sway, 3.5]], 2.6, end);
  strand(canvas, [[44, 12], [50, 7], [56, 8], [58 + sway * 0.6, 13]], 2.6, end);
  strand(canvas, [[49, 22], [56, 23], [60, 28], [58 + sway * 0.6, 33]], 2.6, end);
  strand(canvas, [[48, 36], [56, 39], [60, 45], [55 - sway, 48]], 2.6, end);
  strand(canvas, [[19, 34], [11, 33], [5, 37], [4, 43 + sway]], 2.6, end);
  // 바닥을 짚은 밧줄 끝.
  strand(canvas, [[22, 43], [16, 49], [9, 50], [6 - sway * 0.6, 46]], 2.7, end);
  strand(canvas, [[29, 46], [27, 52], [20 + sway, 53.2]], 2.7, end);
  strand(canvas, [[38, 46], [40, 52], [47 - sway, 53.2]], 2.7, end);
  strand(canvas, [[44, 42], [50, 49], [56 + sway * 0.6, 51]], 2.7, end);
  canvas.ellipse(EGG.x, EGG.y, EGG.rx, EGG.ry, 'ink2');
  strand(canvas, [[21, 38], [13, 40 + k]], 2.8, back);
  strand(canvas, [[43, 13], [48, 8]], 2.8, back);
  for (const lift of [-0.93, -0.72, -0.5, -0.27, -0.04, 0.2, 0.44, 0.67, 0.86]) strand(canvas, winding(lift, sway), 2.5, wound);
  strand(canvas, [[42, 9], [47, 19], [40, 29], [36, 38], [42, 47]], 2.5, wound);
  strand(canvas, [[20, 16], [26, 24], [22, 34], [27, 44]], 2.5, wound);
  canvas.blit(ropeEye, 13, 14 + k).blit(ropeMidEye, 37, 31 - k).blit(ropeSmallEye, 24, 37).blit(ropeSmallEye, 40, 16 + k)
    .blit(ropeTinyEye, 33, 10).blit(ropeTinyEye, 30, 30 + k).blit(ropeTinyEye, 44, 43 - k)
    .blit(ropeTrumpet, 1, 26 + k).blit(ropeTrumpet.flipX(), 49, 1 + k).blit(ropeTrumpet.flipX(), 51, 33 - k);
  return edge(canvas);
}
const ropeHorror = [ropeFrame(0), ropeFrame(1)];

// 르뤼에의 권속
const DEEP_SKIN = { ramp: ['ink2', 'blue0', 'blue1', 'blue1', 'blue2', 'blue2', 'blue3'], base: 0.4, gain: 0.56 };
const DEEP = {
  k: 'ink', a: 'blue0', b: 'blue1', c: 'blue2', d: 'blue3', D: 'blue4', y: 'gold3', Y: 'gold2', o: 'gold1', w: 'paper3',
  s: 'stone1', S: 'stone2', T: 'stone3', P: 'paper1', i: 'ink3', J: 'jade3',
};
const MOSS = ['leaf1', 'leaf2', 'leaf3', 'leaf4'];

/** 오른쪽 위로 기울인다. 가로로 민 다음 세로로 밀어 칸이 새거나 겹치지 않는다. */
function lean(part, slope) {
  const [dx, dy] = [Math.round((part.height - 1) * slope), Math.round((part.width + part.height * slope) * slope)];
  const out = new Canvas(part.width + dx + 2, part.height + dy + 2);
  for (let y = 0; y < part.height; y++) {
    for (let x = 0; x < part.width; x++) {
      const across = x + Math.round((part.height - 1 - y) * slope);
      const color = part.get(x, y);
      if (color) out.set(across + 1, y + Math.round(across * slope) + 1, color);
    }
  }
  return out.outline('ink');
}

/** 모서리가 떨어져 나간 돌문. 새긴 소용돌이가 옥빛으로 샌다. */
function stoneDoor() {
  const canvas = new Canvas(21, 31);
  const chipped = (x, y) => x + y < 4 || 20 - x + y < 3 || x + 30 - y < 3 || (x > 15 && y > 26) || (y < 2 && x > 8 && x < 13);
  for (let y = 0; y < 31; y++) {
    for (let x = 0; x < 21; x++) {
      if (chipped(x, y)) continue;
      const worn = (x * 7 + y * 13) % 11 === 0;
      canvas.set(x, y, x < 2 || y < 2 ? 'stone3' : x > 18 || y > 28 ? 'stone1' : worn ? 'stone1' : 'stone2');
    }
  }
  // 안으로 말려 들어가는 소용돌이.
  let [x, y] = [4, 5];
  for (const [dx, dy] of [[12, 0], [0, 17], [-12, 0], [0, -13], [8, 0], [0, 9], [-4, 0], [0, -5], [1, 0]]) {
    canvas.line(x, y, x + dx, y + dy, 'jade3');
    [x, y] = [x + dx, y + dy];
  }
  // 홈의 오른쪽 아래에 그늘이 져 파인 것으로 보인다.
  const [groove, face] = [colorIndex('jade3'), colorIndex('stone2')];
  for (let j = 0; j < 31; j++) {
    for (let i = 0; i < 21; i++) if (canvas.get(i, j) === groove && canvas.get(i + 1, j + 1) === face) canvas.set(i + 1, j + 1, 'stone1');
  }
  // 위에서 아래로 내려간 금.
  canvas.line(14, 2, 15, 6, 'ink3').line(3, 24, 6, 26, 'ink3').line(6, 26, 6, 30, 'ink3').line(17, 12, 19, 15, 'ink3');
  return canvas;
}
const sleeperDoor = lean(stoneDoor(), 0.25);
/** 돌문 밑을 움켜쥔 손. */
const sleeperGrip = inked([
  '..dd..dd...cc...',
  '.dDcc.dDc..ccb..',
  'dDdc.dDcb.ccbb..',
  'ddcckddcbkcbbba.',
  'dccccccccbbbbbaa',
  '.cccccccbbbbbaa.',
  '..ccbbbbbbbaaa..',
  '....bbbbaaa.....',
], DEEP);
/** 무거운 눈두덩 밑에서 가늘게 뜬 눈. 왼쪽 것이 앞이다. */
const sleeperEyes = [
  sprite(['.kkkkkk.', 'kyyyyyok', 'kwkkyok.', '.kyyok..', '..kk....'], DEEP),
  sprite(['..kkkkkkkk.', 'kkYYYyyyyok', 'kwYkkyyyok.', '.kkyyyook..', '...kkkk....'], DEEP),
];
const sleeperClaws = inked(['PPT.PPT.PPT', 'PTS.PTS.PTS', '.TS..TS..TS', '..S...S...S'], DEEP);

function sleeperFrame(k) {
  const canvas = new Canvas(76, 76);
  const flap = k ? 3 : 0;
  const farFin = { rib: 'blue2', skin: ['blue0', 'blue0', 'ink2'], sag: 0.3 };
  const nearFin = { rib: 'blue3', skin: ['blue2', 'blue1', 'blue1', 'blue0'], sag: 0.3 };
  membrane(canvas, [35, 27 + k], [[31, 5 + flap], [19, 2 + flap], [9, 7 + flap], [3, 16 + flap]], farFin);
  membrane(canvas, [60, 26 + k], [[71, 4 + flap], [74, 20 + flap], [73, 37 + flap * 0.5], [67, 50], [55, 48]], nearFin);
  canvas.outline('ink');

  const dim = { ...DEEP_SKIN, dim: 0.1 };
  const body = new Clay(76, 76);
  body.ball([58, 63, -30], [8.5, 10], dim).ball([45, 47 + k, -10], [18, 16], DEEP_SKIN).ball([36, 63, 0], [8.5, 10.5], DEEP_SKIN);
  body.paint(canvas);
  canvas.blit(sleeperDoor, 37, k);

  const front = new Clay(76, 76);
  front.ball([54, 43 + k, 0], [8, 9.5], DEEP_SKIN);
  front.tube([[54, 38 + k, 4, 4.4], [52, 31 + k, 4, 3.6]], DEEP_SKIN);
  front.ball([21, 32 + k, 20], [17, 17], DEEP_SKIN);
  // 눈 위로 불거진 눈두덩.
  const brow = { ...DEEP_SKIN, base: 0.5 };
  front.tube([[4.5, 36 + k, 60, 1.6], [10, 34 + k, 60, 2.6], [15, 37 + k, 60, 2.2]], brow);
  front.tube([[18, 37 + k, 60, 2.2], [25, 33 + k, 60, 3], [34, 34.5 + k, 60, 1.8]], brow);
  front.paint(canvas);
  canvas.blit(sleeperGrip, 43, 25 + k);

  const flesh = { ramp: ['blue0', 'blue1', 'blue2', 'blue3', 'blue4'], thin: true, halo: true, suckers: 'blue5' };
  const sway = k ? 1.5 : -1.5;
  strand(canvas, [[31, 44], [36, 50], [34 + sway * 0.5, 58], [29 + sway, 60]], 3, flesh);
  strand(canvas, [[6, 43], [11, 50], [11, 57], [6, 60], [3, 56 - sway * 0.5]], 3, flesh);
  strand(canvas, [[27, 46], [30, 55], [27 + sway * 0.5, 63], [22 + sway, 66]], 3.2, flesh);
  strand(canvas, [[10, 46], [14, 54], [16, 62], [12, 68], [6, 67 - sway * 0.5]], 3.2, flesh);
  strand(canvas, [[23, 47], [25, 57], [22 + sway * 0.5, 66], [17 + sway, 70]], 3.4, flesh);
  strand(canvas, [[15, 47], [19, 56], [20, 64], [18 + sway * 0.5, 71], [13 + sway * 0.5, 73]], 3.6, flesh);
  strand(canvas, [[19, 47], [22, 56], [24 + sway * 0.4, 62]], 3.2, flesh);
  canvas.blit(sleeperEyes[0], 6, 37 + k).blit(sleeperEyes[1], 19, 36 + k).blit(sleeperClaws, 28, 70).blit(sleeperClaws, 51, 70);
  // 이마의 주름과 살갗의 얼룩.
  canvas.line(8, 28 + k, 13, 26 + k, 'blue0').line(17, 26 + k, 24, 25 + k, 'blue0').line(27, 26 + k, 32, 28 + k, 'blue0');
  const rng = random(31);
  const spots = Array.from({ length: 150 }, () => [Math.floor(rng.next() * 76), Math.floor(rng.next() * 60) + 14 + k]);
  dot(canvas, spots.filter((_, i) => i % 2).map(([x, y]) => [x, y, 'blue3']), ['blue2']);
  dot(canvas, spots.filter((_, i) => i % 2 === 0).map(([x, y]) => [x, y, 'blue0']), ['blue1']);
  // 오래 잠긴 몸에 앉은 이끼.
  foliage(canvas, [[19, 17 + k, 6, 2.6], [26, 19 + k, 4, 2.2], [13, 20 + k, 3, 2]], MOSS, { seed: 5, exposure: 0 });
  foliage(canvas, [[50, 36 + k, 4, 2.2], [46, 4 + k, 4, 2]], MOSS, { seed: 9, exposure: 0 });
  return edge(canvas);
}
const rlyehSleeper = [sleeperFrame(0), sleeperFrame(1)];

export const beasts = {
  void_drop: voidDrop,
  alien_scout: alienScout,
  void_stalker: voidStalker,
  strange_color: strangeColor,
  mi_go: miGo,
  rahu,
  nameless_wing: namelessWing,
  rope_horror: ropeHorror,
  rlyeh_sleeper: rlyehSleeper,
};
