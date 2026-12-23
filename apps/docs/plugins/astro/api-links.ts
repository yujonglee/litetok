import { readFile } from 'node:fs/promises';
import type { AstroIntegration } from 'astro';
import { brokenLinks } from '../../src/lib/api/links.ts';
import { docsPages } from '../../src/lib/docs-pages.ts';

/** Fail the build if a prerendered docs page links to a missing page or heading. */
export const apiLinks = (): AstroIntegration => ({
  name: 'api-links',
  hooks: {
    'astro:build:done': async ({ dir, logger }) => {
      const pages = new Map<string, string>();
      for (const { href } of docsPages) {
        pages.set(href.replace(/\/$/, ''), await readFile(new URL(`.${href}index.html`, dir), 'utf8'));
      }
      const broken = brokenLinks(pages, ['/docs', '/api']);
      if (broken.length) throw new Error(`Broken reference links:\n${broken.join('\n')}`);
      logger.info(`Checked links on ${pages.size} pages`);
    },
  },
});
