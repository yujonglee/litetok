// Fail the build when a prerendered docs page links to a missing page or heading.
import { fileURLToPath } from 'node:url';
import { languages } from '@stopdividingbyfour/doc-typescript/schema';
import { preview } from 'astro';
import { brokenLinks } from '../src/lib/api/links.ts';

const section = '/docs';
const paths = [section, `${section}/registry`, ...languages.map((language) => `${section}/${language}`)];

const server = await preview({
  root: fileURLToPath(new URL('..', import.meta.url)),
  server: { host: '127.0.0.1', port: 4399 },
  logLevel: 'error',
});
let broken;
try {
  const pages = new Map();
  for (const path of paths) {
    const response = await fetch(`http://127.0.0.1:${server.port}${path}/`);
    if (!response.ok) throw new Error(`${path} returned ${response.status}`);
    pages.set(path, await response.text());
  }
  broken = brokenLinks(pages, [section, '/api']);
} finally {
  await server.stop();
}
if (broken.length > 0) {
  console.error(`Broken reference links:\n${broken.join('\n')}`);
  process.exit(1);
}
console.log(`[api-links] checked the links of ${paths.length} pages`);
process.exit(0);
