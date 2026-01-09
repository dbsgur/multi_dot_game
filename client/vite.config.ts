import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

const fromHere = (path: string) => fileURLToPath(new URL(path, import.meta.url));

export default defineConfig({
  resolve: { alias: { '@shared': fromHere('../shared') } },
  server: { port: 5173, fs: { allow: [fromHere('.'), fromHere('../shared')] } },
  build: { target: 'es2022' },
  test: { include: ['src/**/*.test.ts'] },
});
