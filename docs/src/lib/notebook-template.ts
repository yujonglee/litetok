import type { APIContext } from 'astro';
import { env } from 'cloudflare:workers';
import type { Share } from './shares';
import { notebookCells } from './notebook-cells';

async function notebookTemplate(context: APIContext, mode: 'edit' | 'view') {
  const base = import.meta.env.BASE_URL.replace(/\/?$/, '/');
  const path = base + 'notebook/' + mode + '/';
  const response = import.meta.env.DEV
    ? await fetch(new URL(path, context.url))
    : await env.ASSETS.fetch(new URL(path, context.url));
  if (response.status !== 200) throw new Error(`Notebook template returned ${response.status}`);
  // The static asset's ETag and content length do not describe the rendered HTML.
  return new Response(response.body, { headers: { 'Content-Type': 'text/html; charset=utf-8' } });
}

function escapeText(text: string) {
  return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
}

function sourceBlock(source: string) {
  return `<pre class="overflow-x-auto px-4 py-3 text-sm"><code>${escapeText(source)}</code></pre>`;
}

function attribute(name: string, value: string): HTMLRewriterElementContentHandlers {
  return {
    element(tag) {
      tag.setAttribute(name, value);
    },
  };
}

export async function renderNotebook(context: APIContext, share?: Share) {
  const template = await notebookTemplate(context, share ? 'view' : 'edit');
  const canonical = new URL(context.url.pathname, context.site ?? context.url).href;
  const image = canonical.replace(/\/$/, '') + '/og.png';
  const page = new HTMLRewriter()
    .on('link[rel="canonical"]', attribute('href', canonical))
    .on('meta[property="og:url"]', attribute('content', canonical))
    .on(
      'meta[property="og:image"], meta[property="og:image:url"], meta[name="twitter:image"]',
      attribute('content', image),
    );

  if (!share) {
    // Only the canonical homepage is indexable, not the template assets or snapshots.
    return page
      .on('meta[name="robots"]', {
        element(tag) {
          tag.remove();
        },
      })
      .transform(template);
  }

  const cells = Object.entries(share.cells);
  const description = `Read-only snapshot of ${cells.length} stopdividingbyfour code cells from ${share.createdAt.slice(0, 10)}.`;
  const previous = cells.filter(([id]) => !Object.hasOwn(notebookCells, id));

  return page
    .on(
      'meta[name$="description"], meta[property="og:description"], meta[property="og:image:alt"], meta[name="twitter:image:alt"]',
      attribute('content', description),
    )
    .on('[data-snapshot-cell]', {
      element(tag) {
        const id = tag.getAttribute('id')!;
        const saved = share.cells[id];
        if (saved === notebookCells[id]) return;
        tag.setInnerContent(sourceBlock(saved ?? 'Cell not present in this snapshot.'), { html: true });
      },
    })
    .on('[data-previous-cells]', {
      element(tag) {
        if (!previous.length) {
          tag.remove();
          return;
        }
        const blocks = previous.map(
          ([id, source]) => `<h3 class="font-mono text-sm">${escapeText(id)}</h3>${sourceBlock(source)}`,
        );
        tag.setInnerContent(`<h2>Cells from an earlier version</h2>${blocks.join('')}`, { html: true });
      },
    })
    .transform(template);
}
