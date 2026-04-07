import { readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { describe, expect, it } from 'vitest';
import { outlineTint, spreadGlow, traceEdge, traceOutline } from './outline-shape';
import { edgeName } from './sheet';

/** '#'은 칠한 칸, '~'은 비치는 칸, '.'은 빈칸. */
function pixels(rows: string[]) {
  const alphas = [...rows.join('')].map((cell) => ({ '#': 255, '~': 80 })[cell] ?? 0);
  return { data: new Uint8ClampedArray(alphas.flatMap((alpha) => [9, 9, 9, alpha])), width: rows[0]!.length };
}

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

function traced(rows: string[], box: Box): string[] {
  return drawn(traceOutline(pixels(rows), box), box);
}

function drawn(line: Uint8ClampedArray, box: Box): string[] {
  const width = box.w + 2;
  return Array.from({ length: box.h + 2 }, (_, y) =>
    Array.from({ length: width }, (_, x) => (line[(y * width + x) * 4 + 3] ? 'o' : '.')).join(''),
  );
}

describe('테두리', () => {
  it('몸의 상하좌우에 닿은 빈칸만 한 칸 두께로 두른다', () => {
    expect(traced(['.#.', '###'], { x: 0, y: 0, w: 3, h: 2 })).toEqual(['..o..', '.o.o.', 'o...o', '.ooo.']);
  });

  it('무기와 몸 사이의 틈도 따라가고, 비치는 빛은 두르지 않는다', () => {
    expect(traced(['#.#~~'], { x: 0, y: 0, w: 5, h: 1 })).toEqual(['.o.o...', 'o.o.o..', '.o.o...']);
  });

  it('몸에 갇힌 비치는 빛에는 긋지 않고, 빛이 몸의 가장자리까지 닿아도 둘레는 끊기지 않는다', () => {
    const chest = ['.####.', '#~~~~#', '~~##~~', '~~##~~', '#~~~~#', '##~~##'];
    expect(traced(chest, { x: 0, y: 0, w: 6, h: 6 })).toEqual([
      '..oooo..', '.o....o.', 'o......o', 'o......o', 'o......o', 'o......o', 'o......o', '.oooooo.',
    ]);
  });

  it('몸 밖으로 새어 나온 빛은 빼고, 내민 무기에 붙어 돈다', () => {
    expect(traced(['.~~~..#', '~~#~~~#', '.~~~..#'], { x: 0, y: 0, w: 7, h: 3 })).toEqual([
      '.......o.', '...oooo.o', '..o.....o', '...oooo.o', '.......o.',
    ]);
  });

  it('시트에서 이웃한 그림은 따라가지 않는다', () => {
    expect(traced(['##.##', '##.##'], { x: 3, y: 0, w: 1, h: 2 })).toEqual(['.o.', 'o.o', 'o.o', '.o.']);
  });
});

/** 지금 쓰는 아틀라스. 줄마다 거르지 않고 쓴 색 번호 PNG라 투명도만 읽으면 된다. */
function readAtlas() {
  const png = readFileSync('public/art/atlas.png');
  const chunks = new Map<string, Buffer>();
  for (let at = 8; at < png.length; ) {
    const size = png.readUInt32BE(at);
    chunks.set(png.toString('latin1', at + 4, at + 8), png.subarray(at + 8, at + 8 + size));
    at += size + 12;
  }
  const width = chunks.get('IHDR')!.readUInt32BE(0);
  const alphas = chunks.get('tRNS')!;
  const indices = inflateSync(chunks.get('IDAT')!).filter((_, i) => i % (width + 1) > 0);
  const data = new Uint8ClampedArray(indices.length * 4);
  const colors = chunks.get('PLTE')!;
  indices.forEach((index, i) => {
    data.set([...colors.subarray(index * 3, index * 3 + 3), alphas[index] ?? 255], i * 4);
  });
  const json = readFileSync('public/art/atlas.json', 'utf8');
  return { pixels: { data, width }, frames: (JSON.parse(json) as { frames: Record<string, Placed> }).frames };
}

interface Placed {
  frame: Box;
  anchor: { x: number; y: number };
}

describe('지팡이와 오브를 든 사람의 테두리', () => {
  const { pixels, frames } = readAtlas();

  it.each(['staff/attack/down', 'orb/attack/down', 'orb/down/0', 'orb/up/1', 'orb/side/2'])(
    '%s: 빛이 덮은 얼굴과 가슴에는 선이 없다',
    (name) => {
      const box = frames[`player/${name}`]!.frame;
      const { x, y, w, h } = box;
      const alphaAt = (i: number, j: number) =>
        i < 0 || j < 0 || i >= w || j >= h ? 0 : pixels.data[((y + j) * pixels.width + x + i) * 4 + 3]!;
      const line = drawn(traceOutline(pixels, box), box);
      const inside = line.flatMap((row, j) =>
        [...row].flatMap((cell, i) => {
          const around = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]].map(([dx, dy]) => alphaAt(i - 1 + dx!, j - 1 + dy!));
          return cell === 'o' && around.every((alpha) => alpha > 0) ? [`${i - 1},${j - 1}`] : [];
        }),
      );
      expect(inside).toEqual([]);
    },
  );
});

describe('그림 묶음에 담긴 무기의 자리', () => {
  const { pixels, frames } = readAtlas();
  const people = Object.keys(frames).filter((name) => name.startsWith('player/') && name !== 'player/dead');

  it('사람 그림마다 같은 크기와 기준점으로 한 장씩 있다', () => {
    expect(people).toHaveLength(9 * 12);
    for (const name of people) {
      const [body, edge] = [frames[name]!, frames[edgeName(name)]!];
      expect(edge, name).toBeDefined();
      expect([edge.frame.w, edge.frame.h, edge.anchor], name).toEqual([body.frame.w, body.frame.h, body.anchor]);
    }
  });

  it('무기는 몸 그림 안에만 있고, 어느 자세에서나 둘레의 선이 조금은 보인다', () => {
    for (const name of people) {
      const [body, edge] = [frames[name]!.frame, frames[edgeName(name)]!.frame];
      const { spots, held } = traceEdge(pixels, edge);
      expect(spots.length, name).toBeGreaterThan(0);
      const outside = [...held].filter((cell, at) => {
        const [i, j] = [at % edge.w, Math.floor(at / edge.w)];
        return cell === 1 && pixels.data[((body.y + j) * pixels.width + body.x + i) * 4 + 3] === 0;
      });
      expect(outside, name).toEqual([]);
    }
  });
});

describe('테두리의 색', () => {
  it('무지개만 높이마다 다르고, 천천히 위로 흘러 예순 장면에 제자리로 온다', () => {
    const column = (beat: number) => Array.from({ length: 24 }, (_, up) => outlineTint('rainbow', up, beat));
    expect(new Set(column(0)).size).toBe(24);
    expect(column(5).slice(2)).toEqual(column(0).slice(0, 22));
    expect(column(60)).toEqual(column(0));
    expect(outlineTint('gold', 0, 0)).toBe(outlineTint('gold', 20, 33));
  });

  it('한 장면 사이에 색이 갑자기 바뀌지 않는다', () => {
    const channels = (color: number) => [16, 8, 0].map((shift) => (color >> shift) & 0xff);
    for (let beat = 0; beat < 60; beat++) {
      const [now, next] = [beat, beat + 1].map((at) => channels(outlineTint('rainbow', 0, at)));
      now!.forEach((value, i) => expect(Math.abs(value - next![i]!)).toBeLessThan(30));
    }
  });
});

describe('무기의 자리', () => {
  /** 'o'는 둘레의 선, '#'은 안쪽, '.'은 무기가 없는 칸. */
  const edgePixels = (rows: string[]) => {
    const colors = [...rows.join('')].map((cell) => ({ o: [251, 245, 227, 255], '#': [104, 98, 112, 255] })[cell] ?? [0, 0, 0, 0]);
    return { data: new Uint8ClampedArray(colors.flat()), width: rows[0]!.length };
  };
  const rows = [
    '.......',
    '..ooo..',
    '..o#o..',
    '..ooo..',
    '.......',
  ];
  const box = { x: 1, y: 1, w: 5, h: 3 };

  it('둘레의 선만 하얗게 남기고, 선이 지나는 칸과 무기가 있는 칸을 따로 알려 준다', () => {
    const { line, spots, held } = traceEdge(edgePixels(rows), box);
    const lit = Array.from({ length: box.h }, (_, y) =>
      Array.from({ length: box.w }, (_, x) => (line[(y * box.w + x) * 4 + 3] ? 'o' : '.')).join(''),
    );
    expect(lit).toEqual(['.ooo.', '.o.o.', '.ooo.']);
    expect([...line].every((value) => value === 0 || value === 255)).toBe(true);
    expect(spots).toHaveLength(8);
    expect(spots).toContainEqual([1, 0]);
    expect(spots).not.toContainEqual([2, 1]);
    expect([...held].join('')).toBe('011100111001110');
  });

  it('빛은 무기를 비우고 사방으로 번지며 멀수록 옅다', () => {
    const { held } = traceEdge(edgePixels(rows), box);
    const reach = 2;
    const glow = spreadGlow(held, box.w, box.h, reach);
    const width = box.w + reach * 2;
    const alpha = (x: number, y: number) => glow[((y + reach) * width + x + reach) * 4 + 3]!;
    // 무기가 있는 칸과 닿지 않는 칸은 비어 있다.
    expect([alpha(1, 0), alpha(2, 1), alpha(3, 2)]).toEqual([0, 0, 0]);
    expect(alpha(-2, -2)).toBe(0);
    expect(alpha(1, -1)).toBeGreaterThan(alpha(1, -2));
    expect(alpha(1, -2)).toBeGreaterThan(0);
    expect(alpha(0, 1)).toBe(alpha(4, 1));
    // 그림의 끝에서 옆줄로 넘어가 번지지 않는다.
    const wide = spreadGlow(new Uint8Array([1, 0, 0, 0, 0, 0, 0, 0, 0]), 3, 3, 1);
    const lit = Array.from({ length: 5 }, (_, y) =>
      Array.from({ length: 5 }, (_, x) => (wide[(y * 5 + x) * 4 + 3] ? 'o' : '.')).join(''),
    );
    expect(lit).toEqual(['.o...', 'o.o..', '.o...', '.....', '.....']);
  });
});
