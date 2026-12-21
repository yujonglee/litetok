import { bindings, defineConfig } from 'cf/config';
import manifest from './package.json' with { type: 'json' };
import { workerName } from './project.mjs';

export default defineConfig({
  worker: {
    name: process.env.DOCS_WORKER_NAME || workerName,
    compatibilityDate: '2026-12-16',
    entrypoint: '@astrojs/cloudflare/entrypoints/server',
    env: {
      SHARES: bindings.d1({ id: manifest.config.sharesDatabaseId }),
      SHARE_WRITES: bindings.rateLimit({ namespace: '7410', simple: { limit: 10, period: 60 } }),
    },
    observability: { enabled: true, traces: { enabled: true } },
  },
});
