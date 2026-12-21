import { defineConfig } from 'cf/config';

export default defineConfig({
  worker: {
    name: 'litetok-docs',
    compatibilityDate: '2026-12-16',
    entrypoint: '@astrojs/cloudflare/entrypoints/server',
    observability: { enabled: true, traces: { enabled: true } },
  },
});
