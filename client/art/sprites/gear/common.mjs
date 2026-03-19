import { Canvas, sprite } from '../../lib/canvas.mjs';
import { lambert, tone } from '../../lib/shading.mjs';
import { GRADE_OUTLINE, SPARKLE } from '../items.mjs';

/** 등급의 외곽선을 두른 완성 아이콘. 일반은 먹, 고급은 옥빛, 희귀는 금빛에 반짝임이 붙는다. */
export const graded = (drawing, grade) => {
  const icon = new Canvas(16, 16).blit(drawing).outline(GRADE_OUTLINE[grade]);
  return grade === 2 ? icon.blit(SPARKLE, 13, 0) : icon;
};

/** 왼쪽 여덟 칸만 그리고 오른쪽은 비춘다. shade는 비춘 쪽의 색. */
export const mirrored = (rows, colors, shade) =>
  new Canvas(16, 16).blit(sprite(rows, colors)).blit(sprite(rows, { ...colors, ...shade }).flipX(), 8, 0);

/** 왼쪽 위의 반쪽을 오른쪽 아래로 접어 짝을 만든다. shade는 접힌 쪽의 색. */
export const folded = (rows, colors, shade) => {
  const far = sprite(rows, { ...colors, ...shade });
  const canvas = new Canvas(16, 16);
  for (let y = 0; y < far.height; y++) for (let x = 0; x < far.width; x++) canvas.set(15 - y, 15 - x, far.get(x, y));
  return canvas.map(rows, colors);
};

/** 빛을 받은 구슬. ramp는 어두운 색부터. */
export const ball = (ramp, cx, cy, rx, ry = rx) => {
  const canvas = new Canvas(16, 16);
  for (let y = 0; y < 16; y++) {
    for (let x = 0; x < 16; x++) {
      const [nx, ny] = [(x - cx) / rx, (y - cy) / ry];
      if (nx * nx + ny * ny <= 1) canvas.set(x, y, tone(ramp, 0.42 + lambert(nx, ny) * 0.5));
    }
  }
  return canvas;
};

/** 뒤의 그림과 붙어 보이지 않게 먹선을 두른 것. */
export const framed = (drawing) => new Canvas(drawing.width + 2, drawing.height + 2).blit(drawing, 1, 1).outline('ink');

/** 방패를 오른쪽 아래 구석에 앞세운다. */
export const besideShield = (sword, shield) => {
  const front = framed(shield);
  return new Canvas(16, 16).blit(sword).blit(front, 16 - front.width, 16 - front.height);
};

/** 앞의 그림이 뒤의 그림에 묻히지 않게 겹치는 가장자리에만 선을 넣는다. */
export const inFront = (back, front, dx, dy, color = 'ink') => {
  const edge = new Canvas(16, 16).blit(front, dx, dy).outline(color);
  for (let y = 0; y < 16; y++) {
    for (let x = 0; x < 16; x++) {
      if (edge.get(x, y) && back.get(x, y)) back.set(x, y, color);
    }
  }
  return back.blit(front, dx, dy);
};

/** 염주 알 여덟을 왼쪽 아래부터 꿴다. 맨 아래 한 자리는 비워 둔다. */
export const ring = (beads, cy) => {
  const canvas = new Canvas(16, 16);
  beads.forEach((bead, i) => {
    const angle = Math.PI / 2 + ((i + 1) / 9) * Math.PI * 2;
    canvas.blit(bead, Math.round(6.4 + Math.cos(angle) * 5.2), Math.round(cy + Math.sin(angle) * 4.6));
  });
  return canvas;
};

/** 염주 알 넷을 왼쪽에 놓고 오른쪽에 마주 세운다. 두 알이면 번갈아 쓴다. */
export const strand = (top, first, second = first) => {
  const canvas = new Canvas(16, 16);
  [[4, 0], [2, 2], [1, 5], [3, 7]].forEach(([x, y], i) => {
    const bead = i % 2 ? second : first;
    canvas.blit(bead, x, y + top).blit(bead, 13 - x, y + top);
  });
  return canvas;
};
