import { describe, expect, it } from 'vitest';
import { FrameSplitter, withLength } from './frame-splitter';

const frames = [[1, 2, 3], [], [4], Array.from({ length: 300 }, (_, i) => i & 0xff)];
const stream = Uint8Array.from(frames.flatMap((f) => [...withLength(Uint8Array.from(f))]));

describe('FrameSplitter', () => {
  it.each([1, 2, 3, 5, 7, 64, stream.length])('%i바이트씩 와도 같은 프레임이 나온다', (size) => {
    const splitter = new FrameSplitter();
    const out: number[][] = [];
    for (let at = 0; at < stream.length; at += size) {
      for (const frame of splitter.push(stream.subarray(at, at + size))) out.push([...frame]);
    }
    expect(out).toEqual(frames);
  });

  it('말이 안 되는 길이는 오류다', () => {
    expect(() => new FrameSplitter().push(Uint8Array.of(255, 255, 255, 255))).toThrow(RangeError);
  });
});
