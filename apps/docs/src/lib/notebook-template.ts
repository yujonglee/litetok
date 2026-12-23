import type { APIContext } from 'astro';
import { env } from 'cloudflare:workers';
import { estimateShare } from './share-estimates';
import { notebookUrl, shareImageUrl } from './share-links';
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

function attribute(name: string, value: string): HTMLRewriterElementContentHandlers {
  return {
    element(tag) {
      tag.setAttribute(name, value);
    },
  };
}

/** An absent state opens the default notebook. A missing or invalid share gets a 404. */
export async function renderNotebook(context: APIContext, share?: Share | null) {
  const template = await notebookTemplate(context);
  const rewrite = new HTMLRewriter();
  if (share === null) {
    rewrite.on('main', {
      element(tag) {
        tag.setInnerContent('<h1>Share not found</h1><a href="/">Open notebook</a>', { html: true });
      },
    });
    return new Response(rewrite.transform(template).body, { status: 404, headers: template.headers });
  }

  const base = new URL(context.url.pathname, context.site ?? context.url);
  const canonical = share ? notebookUrl(base, share.id) : base;
  canonical.hash = '';
  const image = share ? shareImageUrl(base, share.id) : new URL('og.png', base);
  rewrite
    .on('link[rel="canonical"]', attribute('href', canonical.href))
    .on('meta[property="og:url"]', attribute('content', canonical.href))
    .on(
      'meta[property="og:image"], meta[property="og:image:url"], meta[name="twitter:image"]',
      attribute('content', image.href),
    );
  if (share) {
    // Only the estimator depends on the share, so render that island and keep the rest prerendered.
    context.locals.share = share;
    const response = await context.rewrite('/notebook/estimator/');
    if (response.status !== 200) throw new Error(`Shared estimator returned ${response.status}`);
    const estimator = await response.text();
    rewrite.on('[data-slot="estimator"]', {
      element(tag) {
        tag.setInnerContent(estimator, { html: true });
      },
    });
    const { text, model, exactTokens } = share;
    const { chars, tokens, naive } = estimateShare(share);
    const title = `~${tokens.toLocaleString('en-US')} tokens (${model}) · stopdividingbyfour`;
    const description = `Estimated ${tokens.toLocaleString('en-US')} tokens with ${model} for ${chars.toLocaleString('en-US')} chars (len/4 guesses ${naive.toLocaleString('en-US')}).`;
    // The draft is data. Escape every possible closing script tag in user text.
    const json = JSON.stringify({ text, model, exactTokens }).replaceAll('<', '\\u003c');
    rewrite
      .on('head', {
        element(tag) {
          tag.append(`<script type="application/json" id="shared-draft">${json}</script>`, { html: true });
        },
      })
      .on('title', {
        element: (tag) => {
          tag.setInnerContent(title);
        },
      })
      .on('meta[property="og:title"], meta[name="twitter:title"]', attribute('content', title))
      .on(
        'meta[name="description"], meta[property="og:description"], meta[name="twitter:description"], meta[property="og:image:alt"], meta[name="twitter:image:alt"]',
        attribute('content', description),
      );
  } else if (!context.url.searchParams.has('text')) {
    rewrite.on('meta[name="robots"]', {
      element(tag) {
        tag.remove();
      },
    });
  }
  return rewrite.transform(template);
}
