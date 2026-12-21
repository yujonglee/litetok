import { defineConfig } from 'cf/config';
import { workerName } from './project.mjs';

export default defineConfig({
  worker: {
    name: workerName,
    compatibilityDate: '2026-12-16',
    entrypoint: '@astrojs/cloudflare/entrypoints/server',
    observability: { enabled: true, traces: { enabled: true } },
  },
});
