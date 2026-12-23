import { bindings, defineConfig } from 'cf/config';
import manifest from './package.json' with { type: 'json' };
import { workerName } from './project.mjs';

export default defineConfig({
  worker: {
    name: process.env.DOCS_WORKER_NAME || workerName,
    compatibilityDate: '2026-12-16',
    entrypoint: '@astrojs/cloudflare/entrypoints/server',
    assets: { htmlHandling: 'drop-trailing-slash' },
    env: {
      SHARES: bindings.d1({ id: manifest.config.sharesDatabaseId }),
      SHARE_WRITES: bindings.rateLimit({ namespace: '7410', simple: { limit: 10, period: 60 } }),
      EXACT_COUNTS: bindings.rateLimit({ namespace: '7411', simple: { limit: 60, period: 60 } }),
      // A draft may render again when its exact count arrives, independently of creating a share.
      SHARE_PREVIEWS: bindings.rateLimit({ namespace: '7412', simple: { limit: 60, period: 60 } }),
      TOKENIZER: bindings.worker({ worker: 'stopdividingbyfour-server' }),
    },
    observability: { enabled: true, traces: { enabled: true } },
  },
});
