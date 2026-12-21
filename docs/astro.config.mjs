import { defineConfig, fontProviders } from 'astro/config';
import mdx from '@astrojs/mdx';
import { satteri } from '@astrojs/markdown-satteri';
import react from '@astrojs/react';
import { codeFences } from '@litetok/notebook-markdown/code-fences';
import tailwindcss from '@tailwindcss/vite';
import { notebookSections } from './plugins/notebook-sections.mjs';
import { rawMdx } from './plugins/raw-mdx.mjs';
import { site } from './project.mjs';

const installed = fontProviders.npm({ remote: false });
const latin = { provider: installed, subsets: ['latin'], styles: ['normal'] };

export default defineConfig({
  site,
  integrations: [react(), mdx({ processor: satteri({ mdastPlugins: [codeFences, notebookSections] }) })],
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
      options: { package: '@fontsource-variable/bricolage-grotesque', file: 'opsz.css' },
    },
  ],
  vite: {
    plugins: [tailwindcss(), rawMdx(new URL('./src/pages/index.mdx', import.meta.url))],
    ssr: { noExternal: [/^@base-ui\//] },
  },
});
