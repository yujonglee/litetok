import { posix } from 'node:path';

const attributes = (html: string, name: string) =>
  [...html.matchAll(new RegExp(`<[a-z][^<>]*?\\s${name}="([^"]*)"`, 'g'))].map(([, value = '']) => value);

/**
 * The links between `pages` that lead nowhere. `pages` maps a path such as `/api/python` to its
 * HTML. Only links into `sections` are checked, since other routes are not static pages.
 */
export function brokenLinks(pages: ReadonlyMap<string, string>, sections: readonly string[]) {
  const ids = new Map([...pages].map(([path, html]) => [path, new Set(attributes(html, 'id'))]));
  const broken = new Set<string>();
  for (const [page, html] of pages) {
    for (const href of attributes(html, 'href')) {
      const url = new URL(href, `http://site${page}`);
      if (url.host !== 'site') continue;
      const path = posix.join(url.pathname, '.').replace(/\/$/, '') || '/';
      if (!sections.some((section) => path === section || path.startsWith(`${section}/`))) continue;
      const id = decodeURIComponent(url.hash.slice(1));
      const targets = ids.get(path);
      if (!targets || (id && !targets.has(id))) broken.add(`${page} links to ${href}`);
    }
  }
  return [...broken];
}
