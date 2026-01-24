import { Canvas, sprite } from '../../lib/canvas.mjs';
import { LEGS } from '../bodies.mjs';

const WIDTH = 16;
const HEIGHT = 24;
/** 공격 그림이 몸 양옆으로 더 나갈 수 있는 폭. */
const REACH = 16;

export const drawAll = (poses, legend) =>
  Object.fromEntries(Object.entries(poses).map(([pose, rows]) => [pose, sprite(rows, legend)]));

/** 부위 [그림, x, y]를 겹쳐 외곽선을 한 번만 두르는 층. 몸은 한 층, 무기는 다른 층이라 겹쳐도 윤곽이 산다. */
export const inked = (...parts) => ({ parts, outlined: true });
/** 외곽선 없는 층. 빛과 이미 두른 외곽선 위의 손에 쓴다. */
export const bare = (...parts) => ({ parts, outlined: false });

function compose(width, left, layers) {
  const canvas = new Canvas(width, HEIGHT);
  for (const { parts, outlined } of layers) {
    const sheet = new Canvas(width, HEIGHT);
    for (const [part, x, y] of parts) sheet.blit(part, left + x, y);
    canvas.blit(outlined ? sheet.outline('ink') : sheet);
  }
  return canvas;
}

/** 공격 그림. 옆으로만 넓어지고 높이는 24 그대로라 이름표와 체력 막대가 흔들리지 않는다. */
export function strike(...layers) {
  const canvas = compose(WIDTH + REACH * 2, REACH, layers);
  const used = (x) => Array.from({ length: HEIGHT }, (_, y) => canvas.get(x, y)).some(Boolean);
  let [from, to] = [REACH, REACH + WIDTH];
  for (let x = 0; x < canvas.width; x++) if (used(x)) [from, to] = [Math.min(from, x), Math.max(to, x + 1)];
  return {
    canvas: new Canvas(to - from, HEIGHT).blit(canvas, -from, 0),
    anchor: { x: (REACH + WIDTH / 2 - from) / (to - from), y: 1 },
  };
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
 * 발을 뗀 1, 2번에서는 머리가 bob만큼 내려간다.
 */
export function walk(layers) {
  const facing = (name) => [0, 1, 2].map((step) => compose(WIDTH, 0, layers(name, step, step === 0 ? 0 : 1)));
  return { down: facing('down'), up: facing('up'), side: facing('side') };
}

export const legsOf = (legend) => drawAll(LEGS, legend);
