import { glob, readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { brokenLinks } from '../src/lib/api/links.ts';

const sections = ['/api'];

/** Fails the build when an API page links to a page or heading that does not exist. */
export function apiLinks() {
  return {
    name: 'api-links',
    hooks: {
      async 'astro:build:done'({ dir, logger }) {
        const cwd = fileURLToPath(dir);
        const pages = new Map();
        for await (const file of glob('api/**/index.html', { cwd })) {
          const path = '/' + file.replaceAll('\\', '/').replace(/\/index\.html$/, '');
          pages.set(path, await readFile(cwd + file, 'utf8'));
        }
        for (const section of sections) if (!pages.has(section)) throw new Error(`${section} was not built in ${cwd}`);
        const broken = brokenLinks(pages, sections);
        if (broken.length > 0) throw new Error(`Broken reference links:\n${broken.join('\n')}`);
        logger.info(`checked the links of ${pages.size} pages`);
      },
    },
  };
}
