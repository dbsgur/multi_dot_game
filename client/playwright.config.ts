import { defineConfig } from '@playwright/test';

/**
 * 이미 떠 있는 것을 쓰려면 주소를 넘긴다.
 * - E2E_API_BASE: 게임 서버. 없으면 cargo로 띄운다.
 * - E2E_CLIENT_URL: 클라이언트. 없으면 빌드해서 띄운다.
 */
const apiBase = process.env.E2E_API_BASE ?? 'http://localhost:8090';
const clientUrl = process.env.E2E_CLIENT_URL ?? 'http://localhost:5173';

export default defineConfig({
  testDir: 'e2e',
  timeout: 30_000,
  workers: 1,
  use: { baseURL: clientUrl, channel: 'chrome', screenshot: 'only-on-failure' },
  webServer: [
    ...(process.env.E2E_API_BASE
      ? []
      : [
          {
            name: 'server',
            command: 'cargo run -p server',
            cwd: '..',
            // `.env`에 적힌 DB에 시험용 캐릭터를 남기지 않는다.
            env: { MEMORY_STORE: '1', DATABASE_URL: '' },
            url: `${apiBase}/api/info`,
            timeout: 600_000,
          },
        ]),
    ...(process.env.E2E_CLIENT_URL
      ? []
      : [
          {
            name: 'client',
            command: 'pnpm build && pnpm preview --port 5173 --strictPort',
            env: { VITE_API_BASE: apiBase },
            url: clientUrl,
            timeout: 120_000,
          },
        ]),
  ],
});
