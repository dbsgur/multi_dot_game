import { gzipSync } from 'node:zlib';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { MAP, cellOf, loadMap } from './map';

const cells = new Uint8Array(MAP.width * MAP.height);
cells[cellOf(-3, 7)] = 4;

describe('맵 받기', () => {
  afterEach(() => vi.unstubAllGlobals());
  const load = (body: BodyInit) => {
    vi.stubGlobal('fetch', async () => new Response(body));
    return loadMap('map');
  };

  it('눌린 맵은 풀고, 웹 서버가 이미 푼 맵은 그대로 쓴다', async () => {
    const [packed, plain] = [await load(gzipSync(cells)), await load(cells)];
    expect(packed.tile(-3, 7)?.name).toBe('water');
    expect(packed.cells).toEqual(cells);
    expect(packed.hash).toBe(plain.hash);
  });
});
