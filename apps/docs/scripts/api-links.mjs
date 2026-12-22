// Fails the build when an API page, as the built Worker renders it, links to a page or heading
// that does not exist.
import { fileURLToPath } from 'node:url';
import { languages } from '@stopdividingbyfour/doc-typescript/schema';
import { preview } from 'astro';
import { brokenLinks } from '../src/lib/api/links.ts';

const section = '/api';
const paths = [section, ...languages.map((language) => `${section}/${language}`)];

const server = await preview({
  root: fileURLToPath(new URL('..', import.meta.url)),
  server: { host: '127.0.0.1', port: 4399 },
  logLevel: 'error',
});
let broken;
try {
  const pages = new Map();
  for (const path of paths) {
    const response = await fetch(`http://127.0.0.1:${server.port}${path}`);
    if (!response.ok) throw new Error(`${path} returned ${response.status}`);
    pages.set(path, await response.text());
  }
  broken = brokenLinks(pages, [section]);
} finally {
  await server.stop();
}
if (broken.length > 0) {
  console.error(`Broken reference links:\n${broken.join('\n')}`);
  process.exit(1);
}
console.log(`[api-links] checked the links of ${paths.length} pages`);
process.exit(0);
