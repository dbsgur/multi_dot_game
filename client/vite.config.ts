import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';

const fromHere = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** 웹 서버가 `.bin`을 눌러 보낸다는 보장이 없으므로 맵은 눌러서 내보낸다. 1.1MB가 140KB가 된다. */
const packMap: Plugin = {
  name: 'pack-map',
  generateBundle(_, bundle) {
    for (const file of Object.values(bundle)) {
      if (file.type === 'asset' && file.names.includes('map.bin')) file.source = gzipSync(file.source, { level: 9 });
    }
  },
};

export default defineConfig({
  plugins: [packMap],
  resolve: { alias: { '@shared': fromHere('../shared') } },
  server: { port: 5173, fs: { allow: [fromHere('.'), fromHere('../shared')] } },
  build: { target: 'es2022' },
  test: { include: ['src/**/*.test.ts'] },
});
