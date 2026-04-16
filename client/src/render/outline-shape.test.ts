import { describe, expect, it } from 'vitest';
import { WEAPONS } from '../game/data';
import { DEFAULT_LOOK, randomLook } from '../game/look';
import { starterGear } from '../game/worn';
import { POSES, type Picture, type Pose, drawFigure } from './figure';
import { outlineTint, spreadGlow, traceEdge, traceOutline } from './outline-shape';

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

/** 기본 모습이 `weapon`을 든 그림. */
function pictureOf(weapon: string, pose: Pose): Picture {
  return drawFigure(DEFAULT_LOOK, starterGear(WEAPONS.find(({ key }) => key === weapon)!.id)).get(pose);
}

const whole = ({ w, h }: Picture): Box => ({ x: 0, y: 0, w, h });

describe('지팡이와 오브를 든 사람의 테두리', () => {
  it.each([
    ['staff', 'attack/down'], ['orb', 'attack/down'], ['orb', 'down/0'], ['orb', 'up/1'], ['orb', 'side/2'],
  ] as const)('%s %s: 빛이 덮은 얼굴과 가슴에는 선이 없다', (weapon, pose) => {
    const picture = pictureOf(weapon, pose);
    const { w, h, data } = picture;
    const alphaAt = (i: number, j: number) => (i < 0 || j < 0 || i >= w || j >= h ? 0 : data[(j * w + i) * 4 + 3]!);
    const line = drawn(traceOutline({ data, width: w }, whole(picture)), whole(picture));
    const inside = line.flatMap((row, j) =>
      [...row].flatMap((cell, i) => {
        const around = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]].map(([dx, dy]) => alphaAt(i - 1 + dx!, j - 1 + dy!));
        return cell === 'o' && around.every((alpha) => alpha > 0) ? [`${i - 1},${j - 1}`] : [];
      }),
    );
    expect(inside).toEqual([]);
  });
});

describe('사람 그림에 담긴 무기의 자리', () => {
  /** 모습마다 머리와 옷이 무기를 가리는 모양이 다르므로 목록의 처음과 끝을 모두 본다. */
  const looks = [DEFAULT_LOOK, randomLook(() => 0.9999)];
  const all = looks.flatMap((look) =>
    WEAPONS.flatMap(({ id, key }) =>
      POSES.map((pose) => [`${look} ${key} ${pose}`, drawFigure(look, starterGear(id)).get(pose)] as const),
    ),
  );

  it('무기마다 열두 장이 있고, 무기 자리는 몸 그림과 크기가 같다', () => {
    expect(all).toHaveLength(looks.length * WEAPONS.length * 12);
    for (const [name, { w, h, data, edge }] of all) {
      expect([data.length, edge.length], name).toEqual([w * h * 4, w * h * 4]);
    }
  });

  it('무기는 몸 그림 안에만 있고, 무기마다 둘레의 선이 보이는 자세가 있다', () => {
    const seen = new Set<string>();
    for (const [name, picture] of all) {
      const { w, data, edge } = picture;
      const { spots, held } = traceEdge({ data: edge, width: w }, whole(picture));
      if (spots.length > 0) seen.add(name.split(' ').slice(0, 2).join(' '));
      const outside = [...held].filter((cell, at) => cell === 1 && data[at * 4 + 3] === 0);
      expect(outside, name).toEqual([]);
    }
    expect(seen.size).toBe(looks.length * WEAPONS.length);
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
