import { colorIndex, darkerIndex } from '../../palette.mjs';
import { Canvas } from '../../lib/canvas.mjs';
import { random } from '../../lib/random.mjs';

const SIZE = 16;
/** 띠의 양 끝 깊이. 어느 씨앗이든 같아서 나란한 칸의 띠가 끊기지 않는다. */
const END = 4;
const [SHALLOW, DEEP] = [3, 6];

// 넘어온 땅의 테두리 색. 그 땅에 가장 많은 색을 한 단계 어둡게 한다. 여기 없는 색은 palette의 단계를 따른다.
const RIM = new Map(
  [
    ['gold3', 'gold2'], ['gold2', 'gold1'], ['gold1', 'wood2'], ['jade3', 'jade2'], ['jade2', 'jade1'], ['jade1', 'leaf0'],
    ['paper3', 'paper1'], ['rose', 'red2'],
  ].map((pair) => pair.map(colorIndex)),
);
function rimOf(tile) {
  const counts = new Map();
  for (const color of tile.pixels) counts.set(color, (counts.get(color) ?? 0) + 1);
  const [[main]] = [...counts].sort((a, b) => b[1] - a[1]);
  return RIM.get(main) ?? darkerIndex(main);
}

/** 가장자리를 따라 3~6px 사이를 오르내리는 깊이 열여섯 개. */
function jagged(rng) {
  const depth = [END];
  for (let i = 1; i < SIZE; i++) {
    const left = SIZE - 1 - i;
    const step = rng.pick([-2, -1, -1, 0, 1, 1, 2]);
    const next = Math.max(SHALLOW, Math.min(DEEP, depth[i - 1] + step));
    depth.push(Math.max(END - left, Math.min(END + left, next)));
  }
  return depth;
}

const SIDES = {
  top: (along, d) => [along, d],
  right: (along, d) => [SIZE - 1 - d, along],
  bottom: (along, d) => [along, SIZE - 1 - d],
  left: (along, d) => [d, along],
};

/**
 * 이웃 땅이 넘어오는 들쭉날쭉한 띠 네 장. 이름은 그 땅이 있는 쪽이다.
 * tile은 넘어오는 쪽의 바닥 그림이다. 끝 한 줄이 어두워 위에 얹힌 것으로 보인다.
 */
export function fringe(tile, seed) {
  const rng = random(seed);
  const rim = rimOf(tile);
  const strip = (place) => {
    const canvas = new Canvas(SIZE, SIZE);
    jagged(rng).forEach((depth, along) => {
      for (let d = 0; d < depth; d++) {
        const [x, y] = place(along, d);
        // 어느 변형끼리든 이어지는 타일이라 같은 자리를 그대로 옮기면 무늬가 경계를 넘어 이어진다.
        canvas.set(x, y, d === depth - 1 ? rim : tile.get(x, y));
      }
    });
    return canvas;
  };
  return Object.fromEntries(Object.entries(SIDES).map(([side, place]) => [side, strip(place)]));
}
