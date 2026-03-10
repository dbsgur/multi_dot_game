/** 0 이상 1 미만의 들쭉날쭉한 수. 같은 번호에는 늘 같은 수라 그릴 때마다 바뀌지 않는다. */
export function noise(a: number, b = 0): number {
  let hash = Math.imul(a, 0x27d4eb2d) ^ Math.imul(b + 1, 0x165667b1);
  hash = Math.imul(hash ^ (hash >>> 15), 0x85ebca6b);
  hash = Math.imul(hash ^ (hash >>> 13), 0xc2b2ae35);
  return ((hash ^ (hash >>> 16)) >>> 0) / 2 ** 32;
}
