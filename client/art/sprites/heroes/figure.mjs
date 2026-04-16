import { Canvas, sprite } from '../../lib/canvas.mjs';
import { colorIndex } from '../../palette.mjs';

const WIDTH = 16;
const HEIGHT = 24;
/** 몸 밖으로 나가는 것(망토, 날개, 후광, 무기의 빛)이 쓸 수 있는 자리. 걷는 그림은 넓어도 32×32다. */
const ROOM = { side: 8, top: 8 };
/** 공격 그림이 몸 양옆으로 더 나갈 수 있는 폭. */
const REACH = 24;

export const drawAll = (poses, legend) =>
  Object.fromEntries(Object.entries(poses).map(([pose, rows]) => [pose, sprite(rows, legend)]));

/** 부위 [그림, x, y]를 겹쳐 외곽선을 한 번만 두르는 층. 몸은 한 층, 무기는 다른 층이라 겹쳐도 윤곽이 산다. */
export const inked = (...parts) => ({ parts, outlined: true });
/** 외곽선 없는 층. 빛과 이미 두른 외곽선 위의 손에 쓴다. */
export const bare = (...parts) => ({ parts, outlined: false });
/** 무기의 층. `inked`와 같게 그리고, 강화한 무기가 빛날 자리로도 적어 둔다. */
export const armed = (...parts) => ({ parts, outlined: true, weapon: true });

/**
 * 부위의 넷째 값으로 적는 자리. 몸의 층에 섞여 있어도 그 층과 따로 그린다.
 * `behind(n)`은 모든 층보다 먼저(n이 클수록 더 뒤에), `ahead(n)`은 그 부위가 든 층의 바로 다음에 그린다.
 * 같은 자리의 부위끼리 한 층이 되어 외곽선을 따로 두른다. `glow`는 외곽선 없는 빛이다.
 */
export const behind = (depth, glow = false) => ({ z: -depth, glow });
export const ahead = (height, glow = false) => ({ z: height, glow });

/** 무기 그림에서 둘레의 선이 차지한 칸과 그 안쪽 칸의 색. 그림으로 쓰지 않고 자리만 알린다. */
const EDGE = colorIndex('paper3');
const CORE = colorIndex('stone1');
const INK = colorIndex('ink');
const edges = new WeakMap();

/** `canvas`에서 무기가 보이는 자리. 둘레의 선과 안쪽이 다른 색으로 칠해져 있다. */
export const edgeOf = (canvas) => edges.get(canvas);

const byDepth = (a, b) => a[3].z - b[3].z;

/** 자리를 적은 부위를 제 층으로 떼어, 그릴 차례대로 늘어놓는다. 무기의 빛은 몸보다 뒤, 망토와 날개보다 앞이다. */
function arrange(layers) {
  const back = [];
  const glows = [];
  const ordered = [];
  const split = (parts, into) => {
    parts.sort(byDepth);
    for (let from = 0; from < parts.length; ) {
      let to = from;
      while (to < parts.length && parts[to][3].z === parts[from][3].z) to++;
      into.push({ parts: parts.slice(from, to), outlined: !parts[from][3].glow });
      from = to;
    }
  };
  for (const layer of layers) {
    const plain = [];
    const front = [];
    for (const part of layer.parts) {
      if (!part[3]) plain.push(part);
      else (part[3].z < 0 ? back : front).push(part);
    }
    if (layer.glow) {
      for (const [canvas, x, y] of plain) {
        const glow = layer.glow(canvas);
        if (glow) glows.push([glow.canvas, x - glow.margin, y - glow.margin]);
      }
    }
    ordered.push({ parts: plain, outlined: layer.outlined, weapon: layer.weapon });
    if (front.length > 0) split(front, ordered);
  }
  const first = [];
  split(back, first);
  if (glows.length > 0) first.push({ parts: glows, outlined: false });
  return [...first, ...ordered];
}

let scratch = new Uint8Array(0);

function compose(width, height, left, top, layers) {
  const size = width * height;
  const canvas = new Canvas(width, height);
  const edge = new Canvas(width, height);
  const [drawn, spots] = [canvas.pixels, edge.pixels];
  if (scratch.length < size) scratch = new Uint8Array(size);
  const sheet = scratch;
  for (const { parts, outlined, weapon } of arrange(layers)) {
    if (parts.length === 0) continue;
    sheet.fill(0, 0, size);
    for (const [part, x, y] of parts) {
      const source = part.pixels;
      const [fromX, fromY] = [Math.max(0, -(left + x)), Math.max(0, -(top + y))];
      const [toX, toY] = [Math.min(part.width, width - left - x), Math.min(part.height, height - top - y)];
      for (let j = fromY; j < toY; j++) {
        const row = (top + y + j) * width + left + x;
        for (let i = fromX; i < toX; i++) {
          const color = source[j * part.width + i];
          if (color) sheet[row + i] = color;
        }
      }
    }
    // 뒤에 그린 층이 덮은 칸은 무기가 보이지 않는 자리다.
    const [core, rim] = weapon ? [CORE, EDGE] : [0, 0];
    for (let y = 0, at = 0; y < height; y++) {
      for (let x = 0; x < width; x++, at++) {
        const color = sheet[at];
        if (color) {
          drawn[at] = color;
          spots[at] = core;
        } else if (
          outlined &&
          ((x > 0 && sheet[at - 1]) || (x < width - 1 && sheet[at + 1]) || (y > 0 && sheet[at - width]) || (y < height - 1 && sheet[at + width]))
        ) {
          drawn[at] = INK;
          spots[at] = rim;
        }
      }
    }
  }
  edges.set(canvas, edge);
  return canvas;
}

/**
 * 같은 크기로 그린 그림들을 같은 테두리로 잘라 { canvas, anchor }로 돌려준다. 몸이 서는 16×24는 늘 남긴다.
 * `anchor`는 발의 자리(몸의 아래 가운데)다. 여럿을 같이 자르므로 걸음마다 크기와 발의 자리가 같다.
 */
function crop(canvases, left, top) {
  const { width, height } = canvases[0];
  let [from, to, first] = [left, left + WIDTH, top];
  for (const { pixels } of canvases) {
    for (let y = 0, at = 0; y < height; y++) {
      for (let x = 0; x < width; x++, at++) {
        if (!pixels[at]) continue;
        if (x < from) from = x;
        if (x >= to) to = x + 1;
        if (y < first) first = y;
      }
    }
  }
  const anchor = { x: (left + WIDTH / 2 - from) / (to - from), y: 1 };
  const cut = (wide) => new Canvas(to - from, height - first).blit(wide, -from, -first);
  return canvases.map((canvas) => {
    const cropped = cut(canvas);
    edges.set(cropped, cut(edgeOf(canvas)));
    return { canvas: cropped, anchor };
  });
}

/** 공격 그림. 무기가 나간 만큼 옆으로 넓다. */
export function strike(...layers) {
  return crop([compose(WIDTH + REACH * 2, HEIGHT + ROOM.top, REACH, ROOM.top, layers)], REACH, ROOM.top)[0];
}

const BODY_POSES = {
  down: ['down', 'downSwing', 'downSwing'],
  up: ['up', 'upSwing', 'upSwing'],
  side: ['side', 'sideForward', 'sideBack'],
};
const LEG_POSES = {
  down: ['stand', 'stepLeft', 'stepRight'],
  up: ['stand', 'stepLeft', 'stepRight'],
  side: ['side', 'sideWide', 'sideWideOther'],
};

/** 몸통과 다리. 정면과 뒷모습의 두 번째 걸음은 첫 번째를 뒤집은 것이다. */
export function torso({ body, legs }, facing, step, dx = 0) {
  const pose = body[BODY_POSES[facing][step]];
  const parts = [[facing !== 'side' && step === 2 ? pose.flipX() : pose, dx, 14]];
  if (legs) parts.unshift([legs[LEG_POSES[facing][step]], dx + (facing === 'side' ? 1 : 0), 21]);
  return parts;
}

/**
 * 걷는 그림 아홉 장. `layers(facing, step, bob)`가 뒤에서 앞 순서로 층을 돌려준다.
 * 발을 뗀 1, 2번에서는 머리가 bob만큼 내려간다. 한 방향의 석 장은 크기와 발의 자리가 같다.
 */
export function walk(layers) {
  const facing = (name) =>
    crop(
      [0, 1, 2].map((step) =>
        compose(WIDTH + ROOM.side * 2, HEIGHT + ROOM.top, ROOM.side, ROOM.top, layers(name, step, step === 0 ? 0 : 1)),
      ),
      ROOM.side,
      ROOM.top,
    );
  return { down: facing('down'), up: facing('up'), side: facing('side') };
}

/** 살갗 색이 드는 그림(주먹 등)을 인종마다 한 번만 그려 두고 꺼내 쓴다. `make(skin)`은 글자 L s S의 색을 받는다. */
export function bySkin(make) {
  const made = new Map();
  return (person) => {
    if (!made.has(person.race)) made.set(person.race, make(person.skin));
    return made.get(person.race);
  };
}
