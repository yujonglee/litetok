import { readFile } from 'node:fs/promises';
import { languages } from '@stopdividingbyfour/doc-typescript/schema';
import type { AstroIntegration } from 'astro';
import { brokenLinks } from '../../src/lib/api/links.ts';

/** Fail the build if a prerendered API page links to a missing page or heading. */
export const apiLinks = (): AstroIntegration => ({
  name: 'api-links',
  hooks: {
    'astro:build:done': async ({ dir, logger }) => {
      const pages = new Map<string, string>();
      for (const language of languages) {
        const path = `api/${language}`;
        pages.set(`/${path}`, await readFile(new URL(`${path}/index.html`, dir), 'utf8'));
      }
      const broken = brokenLinks(pages, ['/api']);
      if (broken.length) throw new Error(`Broken reference links:\n${broken.join('\n')}`);
      logger.info(`Checked links on ${pages.size} pages`);
    },
  },
});
