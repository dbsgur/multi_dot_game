import { Canvas, sprite } from '../lib/canvas.mjs';
import { random } from '../lib/random.mjs';
import { lambert, tone } from '../lib/shading.mjs';

const SIZE = 64;
const SCALE_RAMP = ['ink', 'ink2', 'ink3', 'stone1', 'stone2', 'stone3'];
const BELLY_RAMP = ['ink3', 'stone1', 'stone2', 'stone3', 'paper1'];

/**
 * 똬리 튼 몸통의 중심선. 비스듬히 내려다본 화면 좌표와 깊이로 바꿔 돌려준다.
 * 꼬리 끝에서 시작해 두 바퀴 감고 목으로 올라간다.
 */
function spine(breath) {
  const points = [];
  const push = (x, away, up, radius) =>
    points.push({ x: 32 + x, y: 48 + away * 0.36 - up * 0.92, depth: away * 0.9 + up * 0.42, radius });

  const [outer, start] = [23, 0.5];
  for (let t = 0; t < 1; t += 0.02) {
    push(29 - 8.8 * t, 26 - 15 * t, -2 + 2 * t, 1 + 4.5 * t);
  }
  for (let t = 0; t < 1; t += 0.004) {
    const angle = start + t * Math.PI * 2;
    const reach = outer - 7 * t * t;
    push(Math.cos(angle) * reach, Math.sin(angle) * reach, 9 * Math.max(0, t - 0.4) * 1.6, 5.5 + Math.min(1, t * 3));
  }
  for (let t = 0; t < 1; t += 0.005) {
    const angle = start + t * Math.PI * 1.7;
    const reach = 16 - 4 * t;
    push(Math.cos(angle) * reach, Math.sin(angle) * reach, 8.6 + 5 * t + breath * t, 6.5);
  }
  const from = points.at(-1);
  for (let t = 0; t <= 1; t += 0.01) {
    const [a, b, c] = [(1 - t) ** 2, 2 * t * (1 - t), t * t];
    points.push({
      x: a * from.x + b * 62 + c * 28,
      y: a * from.y + b * (10 + breath) + c * (17 + breath),
      depth: from.depth + 12 * t,
      radius: 6.5 - t,
      neck: t,
    });
  }
  return points;
}

/** 중심선을 따라 공을 굴려 칸마다 가장 앞에 온 몸통의 위치와 기울기를 남긴다. */
function sweep(points) {
  const hits = new Array(SIZE * SIZE);
  let along = 0;
  points.forEach((point, i) => {
    const next = points[Math.min(i + 1, points.length - 1)];
    const before = points[Math.max(i - 1, 0)];
    const length = Math.hypot(next.x - before.x, next.y - before.y) || 1;
    const [tx, ty] = [(next.x - before.x) / length, (next.y - before.y) / length];
    along += Math.hypot(next.x - point.x, next.y - point.y);

    const { x: cx, y: cy, radius } = point;
    for (let y = Math.max(0, Math.floor(cy - radius)); y <= Math.min(SIZE - 1, cy + radius); y++) {
      for (let x = Math.max(0, Math.floor(cx - radius)); x <= Math.min(SIZE - 1, cx + radius); x++) {
        const [dx, dy] = [x - cx, y - cy];
        const inside = radius * radius - dx * dx - dy * dy;
        if (inside < 0) continue;
        const depth = point.depth + Math.sqrt(inside);
        if (hits[y * SIZE + x]?.depth >= depth) continue;
        const [nx, ny] = [dx / radius, dy / radius];
        hits[y * SIZE + x] = { depth, along, across: tx * ny - ty * nx, nx, ny, radius };
      }
    }
  });
  return hits;
}

const SCALE_LENGTH = 5;
const SCALE_WIDTH = 3.4;

function skin({ along, across, nx, ny, radius }, embers) {
  const light = lambert(nx * 0.95, ny * 0.95);
  if (ny > 0.48 && radius > 4) {
    return tone(BELLY_RAMP, 0.62 + light * 0.6 - (Math.floor(along) % 4 === 0 ? 0.24 : 0));
  }
  const lane = ((across + 1) * radius) / SCALE_WIDTH;
  const row = Math.floor(lane);
  const bulge = (lane - row - 0.5) ** 2 * 1.4;
  const cell = along / SCALE_LENGTH + (row % 2) * 0.5 + bulge;
  const part = cell - Math.floor(cell);
  if (radius > 5 && embers[(row * 29 + Math.floor(cell) * 5) % embers.length] > 0.95) {
    return part < 0.3 ? 'red1' : part < 0.62 ? 'red2' : 'gold2';
  }
  return tone(SCALE_RAMP, 0.36 + light * 0.52 - (part < 0.24 ? 0.18 : 0) + (part > 0.76 ? 0.1 : 0));
}

function body(points) {
  const hits = sweep(points);
  const rng = random(12);
  const embers = Array.from({ length: 101 }, () => rng.next());
  const canvas = new Canvas(SIZE, SIZE);
  hits.forEach((hit, at) => {
    const [x, y] = [at % SIZE, Math.floor(at / SIZE)];
    // 앞뒤로 겹친 몸통 사이에 먹선을 넣어 똬리가 뭉개지지 않게 한다.
    const covered = [[1, 0], [-1, 0], [0, 1], [0, -1]].some(
      ([ox, oy]) => canvas.inside(x + ox, y + oy) && hits[(y + oy) * SIZE + x + ox]?.depth - hit.depth > 4,
    );
    canvas.set(x, y, covered ? 'ink' : skin(hit, embers));
  });
  return canvas;
}

/** 목덜미를 따라 솟은 가시. 끝에 불씨가 남아 있다. */
function spikes(canvas, points) {
  const neck = points.filter((point) => point.neck !== undefined);
  for (let i = 6; i < 78; i += 9) {
    const [point, next] = [neck[i], neck[i + 1]];
    const length = Math.hypot(next.x - point.x, next.y - point.y);
    const [tx, ty] = [(next.x - point.x) / length, (next.y - point.y) / length];
    const [nx, ny] = [-ty, tx];
    for (let h = 0; h < 6; h += 0.5) {
      const half = (6 - h) * 0.38;
      for (let w = -half; w <= half; w += 0.5) {
        const x = point.x + nx * (point.radius - 1 + h) + tx * (w - h * 0.5);
        const y = point.y + ny * (point.radius - 1 + h) + ty * (w - h * 0.5);
        canvas.set(Math.round(x), Math.round(y), h > 4 ? 'gold1' : h > 2.5 ? 'red2' : w < 0 ? 'ink3' : 'ink2');
      }
    }
  }
}

const HEAD = {
  s: 'stone1', S: 'stone2', T: 'stone3', d: 'ink3', k: 'ink', y: 'gold3', Y: 'gold2',
  m: 'red0', r: 'red1', R: 'red2', o: 'gold1', t: 'paper3', p: 'stone3', P: 'paper1',
  M: 'ink3', a: 'ink2', A: 'stone1', e: 'red2', h: 'wood5', H: 'wood3', g: 'wood1',
};
const headShape = sprite(
  [
    '...........................hh...',
    '.................hh......hhH....',
    '................hhH.....hhHg....',
    '...............hhHg....hhHg.....',
    '...............hHHg...hhHg......',
    '..............hhHg...hhHg..Aa...',
    '..............hHHg..hhHg.AAMa...',
    '..........TT.ThHgd.ThHgAAMMae...',
    '..TT....TTSSTTSSssTSSgAMMMae....',
    '.TSST.TTSSSSSkkkksSSsAAMMMaAAe..',
    'TSSSSTSSSSSkkkYYkSSssAMMMMAMae..',
    'TSkkSSSSSkkRyyyykSssdAMMMMMae...',
    'TSSkSSSskRyyyykkSSssdAAMMMaa....',
    'TSSSSSSSskkkkksSSsssdAMMMMMAAe..',
    'dsSSSSSSSSSsssSSssssdAAMMMMMae..',
    'dstsstssstssstssdssddAMMMMMae...',
    '.ktmktmmktmmktmmkdssdAAMMMaa....',
    '.ktmmtmmmmmmmmmrkkdsdAMMMMMAe...',
    '..t.mmmmrrRRRRrrrkdsdAAMMMae....',
    '....mmrrRRooooRRrkdsdAMMMMa.....',
    '..t.mrRRoooooRRrrkdsdAAMMMae....',
    '..tmmtmRRRtmmRtmkkdsdAMMMa......',
    '..stmstmmtsmtstkkdssdAMMa.......',
    '..dsSsSsSsSsSskddsssdAAa........',
    '...dPPPPPPPPPsssssddAAe.........',
    '.....ppppppppddddd..............',
  ],
  HEAD,
);

function curve(canvas, [x0, y0], [x1, y1], [x2, y2]) {
  for (let t = 0; t <= 1; t += 0.01) {
    const [a, b, c] = [(1 - t) ** 2, 2 * t * (1 - t), t * t];
    canvas.set(Math.round(a * x0 + b * x1 + c * x2), Math.round(a * y0 + b * y1 + c * y2), t < 0.7 ? 'wood5' : 'wood3');
  }
}

function imugi(breath) {
  const points = spine(breath);
  const serpent = new Canvas(SIZE, SIZE);
  spikes(serpent, points);
  serpent.blit(body(points)).outline('ink');

  const canvas = new Canvas(SIZE, SIZE).ellipse(32, 57.5, 30, 6, 'shadow');
  canvas.blit(serpent);
  canvas.blit(new Canvas(34, 28).blit(headShape, 1, 1).outline('ink'), 0, 1 + breath);
  curve(canvas, [2, 16 + breath], [-2, 28], [7, 36 - breath * 2]);
  curve(canvas, [6, 27 + breath], [15, 34], [6, 44 - breath * 2]);
  for (const [x, y, color] of [[40, 4, 'red2'], [49, 9, 'gold1'], [60, 30, 'red2'], [2, 40, 'gold1'], [58, 14, 'red2']]) {
    canvas.set(x + breath, y - breath * 2, color);
  }
  return canvas;
}

export const boss = { ashen_imugi: [imugi(0), imugi(1)] };
