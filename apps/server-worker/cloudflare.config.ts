import { bindings, defineConfig, defineContainer, exports } from 'cf/config';
import * as entrypoint from './src/index.ts' with { type: 'cf-worker' };

const tokenizerServer = defineContainer({
  name: 'stopdividingbyfour-server',
  schedulingPolicy: 'durable-object',
  images: {
    server: { dockerfile: '../server/Dockerfile', buildContext: '../..' },
  },
});

export default defineConfig({
  worker: {
    name: 'stopdividingbyfour-server',
    compatibilityDate: '2026-12-16',
    entrypoint,
    // Private: other Workers in the account call it through a service binding.
    workersDev: false,
    previewUrls: false,
    env: {
      OPENAI_API_KEY: bindings.secret(),
      ANTHROPIC_API_KEY: bindings.secret(),
    },
    exports: {
      TokenizerServer: exports.durableObject({ storage: 'sqlite', container: tokenizerServer }),
    },
    observability: { enabled: true, traces: { enabled: true } },
  },
  containers: [tokenizerServer],
});
