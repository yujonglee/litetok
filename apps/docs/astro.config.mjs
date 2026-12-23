import { defineConfig, fontProviders } from 'astro/config';
import mdx from '@astrojs/mdx';
import { satteri } from '@astrojs/markdown-satteri';
import cloudflare from '@astrojs/cloudflare';
import { cacheCloudflare } from '@astrojs/cloudflare/cache';
import react from '@astrojs/react';
import { codeFences } from '@stopdividingbyfour/notebook-markdown/code-fences';
import { math } from '@stopdividingbyfour/notebook-markdown/math';
import tailwindcss from '@tailwindcss/vite';
import { apiDocs } from './plugins/vite/api-docs.ts';
import { apiLinks } from './plugins/astro/api-links.ts';
import { clientParsed } from './plugins/astro/client-parsed.ts';
import { corpusSamples } from './plugins/vite/corpus-samples.ts';
import { estimatorModels } from './plugins/vite/estimator-models.ts';
import { imageRules } from './plugins/vite/image-rules.ts';
import { notebookFences } from './plugins/vite/notebook-fences.ts';
import { notebookSections } from './plugins/markdown/notebook-sections.ts';
import { benchmarkInputs } from './plugins/benchmark-inputs.ts';
import { packageName, repository, site } from './project.mjs';
import { docsNav } from './src/lib/docs-pages.ts';
import { socialCardColors } from './theme-colors.mjs';

const installed = fontProviders.npm({ remote: false });
const latin = { provider: installed, subsets: ['latin'], styles: ['normal'] };

export default defineConfig({
  site,
  output: 'server',
  trailingSlash: 'never',
  // Astro 7 drops line breaks next to inline elements by default, which joins words in wrapped prose.
  compressHTML: true,
  redirects: {
    '/inference': '/docs/inference',
    '/api': '/docs',
    '/api/python': '/docs/python',
    '/api/typescript': '/docs/typescript',
    '/api/python.md': '/docs/python.md',
    '/api/python.mdx': '/docs/python.mdx',
    '/api/typescript.md': '/docs/typescript.md',
    '/api/typescript.mdx': '/docs/typescript.mdx',
    '/api/ts.md': '/docs/ts.md',
    '/api/ts.mdx': '/docs/ts.mdx',
    '/api/examples/[variant].json': '/docs/examples/[variant].json',
  },
  adapter: cloudflare({ imageService: 'passthrough' }),
  cache: { provider: cacheCloudflare() },
  routeRules: {
    // Serve a stale notebook while refreshing it. Every deploy starts with an empty cache.
    '/': { maxAge: 300, swr: 86400 },
    '/og.png': { maxAge: 86400 },
    '/s/[id]/og.png': { maxAge: 86400 },
    '/a/script.js': { maxAge: 300 },
  },
  session: false,
  integrations: [
    apiLinks(),
    clientParsed(),
    react(),
    mdx({
      processor: satteri({
        features: { math: true },
        mdastPlugins: [codeFences, notebookSections],
        hastPlugins: [math],
      }),
    }),
  ],
  build: { inlineStylesheets: 'always' },
  fonts: [
    {
      ...latin,
      name: 'Geist Variable',
      cssVariable: '--font-geist',
      weights: ['100 900'],
      options: { package: '@fontsource-variable/geist' },
    },
    {
      ...latin,
      name: 'Geist Mono Variable',
      cssVariable: '--font-geist-mono',
      weights: ['100 900'],
      fallbacks: ['ui-monospace', 'monospace'],
      options: { package: '@fontsource-variable/geist-mono' },
    },
    {
      ...latin,
      name: 'Bricolage Grotesque Variable',
      cssVariable: '--font-bricolage-grotesque',
      weights: ['200 800'],
      // Astro matches regular Arial, but headings are semibold. See `Heading Fallback` in theme.css.
      fallbacks: ['Heading Fallback', 'sans-serif'],
      optimizedFallbacks: false,
      options: { package: '@fontsource-variable/bricolage-grotesque', file: 'opsz.css' },
    },
  ],
  vite: {
    // Read the package manifest and theme at build time, outside the Workers runtime.
    define: {
      __BENCHMARK_INPUTS__: JSON.stringify(benchmarkInputs()),
      __DOCS_NAV__: JSON.stringify(docsNav),
      __NOTEBOOK_PROJECT__: JSON.stringify({ packageName, repository, site }),
      __SOCIAL_CARD_COLORS__: JSON.stringify(socialCardColors),
    },
    plugins: [tailwindcss(), notebookFences(), estimatorModels(), imageRules(), corpusSamples(), apiDocs()],
    // Scan the notebook islands and lazy editors before the first client render.
    optimizeDeps: {
      entries: ['src/components/**/*.tsx', '../../packages/notebook-react/src/blocks/*.tsx'],
    },
    ssr: {
      noExternal: [/^@base-ui\//],
      // Avoid reloading the Workers runtime mid-render on the first dev request.
      optimizeDeps: {
        include: [
          'astro-seo',
          'motion',
          '@stopdividingbyfour/ui > @base-ui/react/dialog',
          '@stopdividingbyfour/notebook-react > @tanstack/react-hotkeys',
        ],
      },
    },
  },
});
