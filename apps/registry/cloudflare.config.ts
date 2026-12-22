import { defineConfig } from 'cf/config';
import { domain } from './config.ts';

export default defineConfig({
  worker: {
    name: 'stopdividingbyfour-registry',
    compatibilityDate: '2026-12-16',
    // Released SDKs fetch from this host, so it must keep working.
    domains: [domain],
    workersDev: false,
    previewUrls: false,
    assets: { htmlHandling: 'none', notFoundHandling: 'none' },
  },
});
