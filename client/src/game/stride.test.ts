import { describe, expect, it } from 'vitest';
import { Dir } from '../net/protocol';
import { strideDir, strideEnd } from './stride';

const step = (size: number) => ({ shape: 'step', size });
const backstep = (size: number) => ({ shape: 'backstep', size });
const open = () => true;
/** x가 `wall`인 칸에만 벽이 서 있다. */
const wallAt = (wall: number) => (x: number) => x !== wall;

describe('이동 스킬로 설 자리', () => {
  it('바라보는 쪽으로 정한 칸만큼 간다', () => {
    const from = { x: 10, y: 20 };
    expect(strideEnd(step(4), from, Dir.Right, open)).toEqual({ x: 14, y: 20 });
    expect(strideEnd(step(4), from, Dir.Left, open)).toEqual({ x: 6, y: 20 });
    expect(strideEnd(step(3), from, Dir.Up, open)).toEqual({ x: 10, y: 17 });
    expect(strideEnd(step(6), from, Dir.Down, open)).toEqual({ x: 10, y: 26 });
  });

  it('물러서는 스킬은 바라보는 쪽의 반대로 간다', () => {
    const from = { x: 10, y: 20 };
    expect([Dir.Down, Dir.Up, Dir.Left, Dir.Right].map((dir) => strideDir(backstep(4), dir))).toEqual([
      Dir.Up, Dir.Down, Dir.Right, Dir.Left,
    ]);
    expect(strideEnd(backstep(4), from, Dir.Right, open)).toEqual({ x: 6, y: 20 });
    expect(strideEnd(backstep(4), from, Dir.Up, open)).toEqual({ x: 10, y: 24 });
  });

  it('걸을 수 없는 칸 앞에서 멈추고, 벽 너머가 비어 있어도 넘지 않는다', () => {
    const from = { x: 10, y: 20 };
    expect(strideEnd(step(5), from, Dir.Right, wallAt(13))).toEqual({ x: 12, y: 20 });
    expect(strideEnd(step(5), from, Dir.Right, wallAt(12))).toEqual({ x: 11, y: 20 });
    expect(strideEnd(backstep(4), from, Dir.Right, wallAt(7))).toEqual({ x: 8, y: 20 });
  });

  it('바로 앞이 막혀 한 칸도 못 가면 갈 자리가 없다', () => {
    const from = { x: 10, y: 20 };
    expect(strideEnd(step(5), from, Dir.Right, wallAt(11))).toBeNull();
    expect(strideEnd(backstep(4), from, Dir.Right, wallAt(9))).toBeNull();
    expect(strideEnd(step(5), from, Dir.Left, wallAt(11))).toEqual({ x: 5, y: 20 });
  });
});
