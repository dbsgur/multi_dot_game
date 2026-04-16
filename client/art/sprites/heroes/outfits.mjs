import { sprite } from '../../lib/canvas.mjs';
import { COAT, LEGS, ROBE } from '../bodies.mjs';

/**
 * 옷의 색. `shared/data/looks.json`의 `outfit_colors`와 같은 순서다.
 * `cloth`는 밝은 쪽부터 넷, `collar`는 깃과 소매 끝 둘, `belt`는 허리띠와 고름 셋, `pants`와 `shoes`는 둘씩.
 */
export const OUTFIT_COLORS = [
  {
    key: 'indigo', cloth: ['blue2', 'blue1', 'blue0', 'ink2'], collar: ['paper3', 'paper1'],
    belt: ['red3', 'red2', 'red1'], pants: ['paper2', 'paper1'], shoes: ['ink3', 'ink2'],
  },
  {
    key: 'sky', cloth: ['blue5', 'blue4', 'blue3', 'blue2'], collar: ['paper3', 'paper1'],
    belt: ['red3', 'red2', 'red1'], pants: ['paper2', 'paper1'], shoes: ['ink3', 'ink2'],
  },
  {
    key: 'green', cloth: ['leaf4', 'leaf3', 'leaf2', 'leaf1'], collar: ['gold3', 'gold2'],
    belt: ['wood3', 'wood2', 'wood1'], pants: ['wood3', 'wood2'], shoes: ['wood1', 'wood0'],
  },
  {
    key: 'jade', cloth: ['jade3', 'jade2', 'jade1', 'blue0'], collar: ['gold3', 'gold2'],
    belt: ['gold3', 'gold2', 'gold1'], pants: ['jade1', 'blue0'], shoes: ['ink3', 'ink2'],
  },
  {
    key: 'red', cloth: ['red3', 'red2', 'red1', 'red0'], collar: ['paper3', 'paper1'],
    belt: ['gold3', 'gold2', 'gold1'], pants: ['ink3', 'ink2'], shoes: ['ink3', 'ink2'],
  },
  {
    key: 'plum', cloth: ['plum3', 'plum2', 'plum1', 'plum0'], collar: ['paper3', 'paper1'],
    belt: ['jade3', 'jade2', 'jade1'], pants: ['stone3', 'stone2'], shoes: ['ink3', 'ink2'],
  },
  {
    key: 'white', cloth: ['paper3', 'paper2', 'paper1', 'stone3'], collar: ['gold2', 'gold1'],
    belt: ['blue3', 'blue2', 'blue1'], pants: ['stone3', 'stone2'], shoes: ['ink3', 'ink2'],
  },
  {
    key: 'gray', cloth: ['paper1', 'stone3', 'stone2', 'stone1'], collar: ['paper2', 'paper1'],
    belt: ['wood3', 'wood2', 'wood1'], pants: ['stone2', 'stone1'], shoes: ['wood3', 'wood2'],
  },
  {
    key: 'black', cloth: ['stone1', 'ink3', 'ink2', 'ink'], collar: ['plum3', 'plum2'],
    belt: ['gold3', 'gold2', 'gold1'], pants: ['ink3', 'ink2'], shoes: ['plum1', 'plum0'],
  },
  {
    key: 'ochre', cloth: ['straw3', 'straw2', 'straw1', 'wood1'], collar: ['paper3', 'paper1'],
    belt: ['blue3', 'blue2', 'blue1'], pants: ['wood3', 'wood2'], shoes: ['wood1', 'wood0'],
  },
];

/** 옷의 모양. `looks.json`의 `outfits`와 같은 순서다. */
export const OUTFITS = [{ key: 'coat' }, { key: 'robe' }];

/** 저고리와 바지(또는 치마)의 글자 → 색. */
function coatLegend({ cloth, collar, belt, pants, shoes }, sex, skin) {
  const skirt = sex === 'female';
  return {
    ...skin,
    A: cloth[0], a: cloth[1], q: cloth[2],
    B: cloth[0], b: cloth[1], D: cloth[2],
    w: collar[0], W: collar[1],
    R: belt[0], r: belt[1], d: belt[2],
    // 치마는 저고리보다 한 단계 짙어 위아래가 나뉘어 보인다.
    F: skirt ? cloth[1] : cloth[1], f: skirt ? cloth[2] : cloth[1], V: skirt ? cloth[3] : cloth[2],
    p: pants[0], P: pants[1], k: shoes[0], K: shoes[1],
  };
}

/** 두루마기의 글자 → 색. */
function robeLegend({ cloth, collar, belt, shoes }, skin) {
  return {
    ...skin,
    P: cloth[0], p: cloth[1], q: cloth[2], Q: cloth[3],
    w: collar[0], W: collar[1],
    T: belt[0], t: belt[1], i: belt[2],
    k: shoes[0], K: shoes[1],
  };
}

const drawAll = (poses, legend) =>
  Object.fromEntries(Object.entries(poses).map(([pose, rows]) => [pose, sprite(rows, legend)]));

/**
 * 옷을 입은 몸. `body`는 자세마다의 몸통이고, 저고리에는 다리 `legs`가 따로 있다(두루마기에는 신발까지 들어 있다).
 * `sex`는 'male'이나 'female', `skin`은 손의 살갗 색이다.
 */
export function dress(outfit, color, sex, skin) {
  const tones = OUTFIT_COLORS[color];
  if (OUTFITS[outfit].key === 'robe') return { body: drawAll(ROBE[sex], robeLegend(tones, skin)) };
  const legend = coatLegend(tones, sex, skin);
  return { body: drawAll(COAT[sex], legend), legs: drawAll(LEGS[sex], legend) };
}
