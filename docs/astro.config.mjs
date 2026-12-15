import { defineConfig } from 'astro/config';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  build: { inlineStylesheets: 'always' },
  vite: {
    plugins: [tailwindcss()],
    build: { assetsInlineLimit: 192 * 1024 },
  },
});
