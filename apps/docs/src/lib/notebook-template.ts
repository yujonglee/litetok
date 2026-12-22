import type { APIContext } from 'astro';
import { env } from 'cloudflare:workers';

async function notebookTemplate(context: APIContext) {
  const base = import.meta.env.BASE_URL.replace(/\/?$/, '/');
  const path = base + 'notebook/edit/';
  const response = import.meta.env.DEV
    ? await fetch(new URL(path, context.url))
    : await env.ASSETS.fetch(new URL(path, context.url));
  if (response.status !== 200) throw new Error(`Notebook template returned ${response.status}`);
  // The static asset's ETag and content length do not describe the rendered HTML.
  return new Response(response.body, { headers: { 'Content-Type': 'text/html; charset=utf-8' } });
}

function attribute(name: string, value: string): HTMLRewriterElementContentHandlers {
  return {
    element(tag) {
      tag.setAttribute(name, value);
    },
  };
}

export async function renderNotebook(context: APIContext) {
  const template = await notebookTemplate(context);
  const canonical = new URL(context.url.pathname, context.site ?? context.url).href;
  const image = canonical.replace(/\/$/, '') + '/og.png';
  // Only the canonical homepage is indexable, not the template assets or shares.
  return new HTMLRewriter()
    .on('link[rel="canonical"]', attribute('href', canonical))
    .on('meta[property="og:url"]', attribute('content', canonical))
    .on(
      'meta[property="og:image"], meta[property="og:image:url"], meta[name="twitter:image"]',
      attribute('content', image),
    )
    .on('meta[name="robots"]', {
      element(tag) {
        tag.remove();
      },
    })
    .transform(template);
}
