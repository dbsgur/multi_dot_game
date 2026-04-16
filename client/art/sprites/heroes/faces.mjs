import { sprite } from '../../lib/canvas.mjs';

// 머리카락 없는 머리 16×13. 인종이 살갗 색과 귀와 엄니를, 성별이 눈썹과 볼과 턱을 정한다.
// 눈은 어느 머리 모양을 얹어도 같은 자리다: 정면은 (5, 9)와 (10, 9)부터 두 칸, 옆모습은 (3, 9)부터 두 칸.

/** `shared/data/looks.json`의 `races`와 같은 순서. 살갗은 밝은 쪽부터 L s S, 볼은 c, 엄니는 v V. */
export const RACES = [
  { key: 'human', skin: { L: 'skin3', s: 'skin2', S: 'skin1', c: 'rose' } },
  { key: 'elf', skin: { L: 'paper3', s: 'skin3', S: 'skin2', c: 'rose' } },
  { key: 'orc', skin: { L: 'leaf5', s: 'leaf4', S: 'leaf3', c: 'leaf2', v: 'paper3', V: 'paper1' } },
];

/** `looks.json`의 `sexes`와 같은 순서. */
export const SEXES = [{ key: 'male' }, { key: 'female' }];

const SKULL = {
  down: [
    '................',
    '................',
    '................',
    '.....LLLsss.....',
    '....LLLLssss....',
    '...LLLLLsssss...',
    '...LLLLLssssS...',
    '...LLLssssssS...',
    '..LLLLssssssSS..',
    '..LLLesssseSSS..',
    '..SLLesssseSSS..',
    '...LsssssssSS...',
    '....LssssSSS....',
  ],
  up: [
    '................',
    '................',
    '................',
    '.....LLLsss.....',
    '....LLLLssss....',
    '...LLLLLsssss...',
    '...LLLLLssssS...',
    '...LLLssssssS...',
    '..LLLLssssssSS..',
    '..LLLssssssSSS..',
    '..SLLssssssSSS..',
    '...LsssssssSS...',
    '....ssSssSSS....',
  ],
  side: [
    '................',
    '................',
    '................',
    '.....LLLsss.....',
    '....LLLLssss....',
    '...LLLLLsssssS..',
    '..LLLLLssssssS..',
    '..LLLsssssssSS..',
    '..LLsssssLssSS..',
    '..LesssssLsSSS..',
    '..LessssssSSSS..',
    '..sssssSssSSS...',
    '...sssSSSSS.....',
  ],
};

/** 머리 모양을 얹기 전에 찍는 점 [x, y, 글자]. 복면이 입을 가리면 `mouth`를 찍지 않는다. */
const FACES = {
  human: {
    male: { down: [[5, 8, 'S'], [10, 8, 'S']], side: [[3, 8, 'S']] },
    female: {
      down: [[4, 11, 'c'], [11, 11, 'c'], [4, 12, '.'], [11, 12, '.'], [3, 11, '.'], [12, 11, '.']],
      side: [[3, 11, 'c'], [2, 11, '.']],
    },
  },
  elf: {
    male: { down: [[5, 8, 'S'], [10, 8, 'S']], side: [[3, 8, 'S']] },
    female: {
      down: [[4, 11, 'c'], [11, 11, 'c'], [4, 12, '.'], [11, 12, '.'], [3, 11, '.'], [12, 11, '.']],
      side: [[3, 11, 'c'], [2, 11, '.']],
    },
  },
  orc: {
    male: {
      down: [[3, 8, 'S'], [4, 8, 'S'], [5, 8, 'S'], [6, 8, 'S'], [9, 8, 'S'], [10, 8, 'S'], [11, 8, 'S'], [12, 8, 'S']],
      side: [[2, 8, 'S'], [3, 8, 'S'], [4, 8, 'S']],
    },
    female: { down: [[4, 11, 'c'], [11, 11, 'c'], [3, 11, '.'], [12, 11, '.']], side: [[3, 11, 'c']] },
  },
};

/** 아래턱에서 솟은 엄니. 여자는 짧다. */
const TUSKS = {
  male: { down: [[4, 11, 'v'], [11, 11, 'v'], [4, 12, 'V'], [11, 12, 'V']], side: [[2, 11, 'v'], [3, 12, 'V']] },
  female: { down: [[4, 12, 'v'], [11, 12, 'v']], side: [[3, 12, 'v']] },
};

/** 머리 모양 위에 찍는 귀. 머리카락 밖으로 솟아야 해서 맨 나중에 찍는다. */
const EARS = {
  human: { down: [], up: [], side: [] },
  elf: {
    down: [[0, 8, 'L'], [0, 9, 'L'], [1, 9, 'L'], [1, 10, 's'], [15, 8, 'S'], [14, 9, 'S'], [15, 9, 'S'], [14, 10, 'S']],
    up: [[0, 8, 'L'], [0, 9, 'L'], [1, 9, 'L'], [1, 10, 's'], [15, 8, 'S'], [14, 9, 'S'], [15, 9, 'S'], [14, 10, 'S']],
    side: [[11, 7, 's'], [10, 8, 'L'], [11, 8, 'S'], [9, 9, 'L'], [10, 9, 's'], [8, 10, 's'], [9, 10, 'S']],
  },
  orc: {
    down: [[1, 9, 'L'], [2, 9, 's'], [13, 9, 's'], [14, 9, 'S']],
    up: [[1, 9, 'L'], [2, 9, 's'], [13, 9, 's'], [14, 9, 'S']],
    side: [[9, 8, 'L'], [8, 9, 'L'], [9, 9, 's'], [8, 10, 's']],
  },
};

const stamp = (canvas, points, legend) => {
  for (const [x, y, key] of points ?? []) canvas.set(x, y, key === '.' ? 0 : legend[key]);
};

/**
 * 머리카락을 얹기 전의 머리 한 장. `mouth`가 거짓이면 엄니를 그리지 않는다.
 * 귀는 머리 모양을 얹은 뒤 `drawEars`로 따로 찍는다.
 */
export function skull(race, sex, facing, { mouth = true } = {}) {
  const legend = { ...RACES[race].skin, e: 'ink' };
  const [raceKey, sexKey] = [RACES[race].key, SEXES[sex].key];
  const canvas = sprite(SKULL[facing], legend);
  stamp(canvas, FACES[raceKey][sexKey][facing], legend);
  if (raceKey === 'orc' && mouth) stamp(canvas, TUSKS[sexKey][facing], legend);
  return canvas;
}

export function drawEars(canvas, race, facing) {
  stamp(canvas, EARS[RACES[race].key][facing], RACES[race].skin);
  return canvas;
}
