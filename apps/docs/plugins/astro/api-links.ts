import { readFile } from 'node:fs/promises';
import { languages } from '@stopdividingbyfour/doc-typescript/schema';
import type { AstroIntegration } from 'astro';
import { brokenLinks } from '../../src/lib/api/links.ts';

/** Fail the build if a prerendered docs page links to a missing page or heading. */
export const apiLinks = (): AstroIntegration => ({
  name: 'api-links',
  hooks: {
    'astro:build:done': async ({ dir, logger }) => {
      const pages = new Map<string, string>();
      const paths = ['docs', 'docs/registry', ...languages.map((language) => `docs/${language}`)];
      for (const path of paths) {
        pages.set(`/${path}`, await readFile(new URL(`${path}/index.html`, dir), 'utf8'));
      }
      const broken = brokenLinks(pages, ['/docs', '/api']);
      if (broken.length) throw new Error(`Broken reference links:\n${broken.join('\n')}`);
      logger.info(`Checked links on ${pages.size} pages`);
    },
  },
});
