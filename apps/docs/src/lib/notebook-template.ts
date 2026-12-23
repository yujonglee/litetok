import type { APIContext } from 'astro';
import { env } from 'cloudflare:workers';
import { applyChanges } from './apply-changes';
import { homePage, notFoundPage, sharePage } from './notebook-pages';
import { estimateShare } from './share-estimates';
import type { Share } from './shares';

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

/** Render the island for one share. `rewrite` takes no props, so the page reads the share from `locals`. */
async function renderEstimator(context: APIContext, share: Share) {
  context.locals.share = share;
  const response = await context.rewrite('/notebook/estimator/');
  if (response.status !== 200) throw new Error(`Shared estimator returned ${response.status}`);
  return response.text();
}

/** An absent share opens the default notebook. A missing or invalid share gets a 404. */
export async function renderNotebook(context: APIContext, share?: Share | null) {
  const base = new URL(context.url.pathname, context.site ?? context.url);
  const template = await notebookTemplate(context);
  if (share === null) {
    const { body, headers } = applyChanges(template, notFoundPage);
    return new Response(body, { status: 404, headers });
  }
  if (!share) return applyChanges(template, homePage(base, { hasDraft: context.url.searchParams.has('text') }));
  return applyChanges(template, sharePage(base, share, estimateShare(share), await renderEstimator(context, share)));
}
