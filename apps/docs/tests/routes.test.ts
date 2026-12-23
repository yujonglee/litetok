import { beforeAll, describe, expect, it } from 'vitest';
import { readNotebook } from '../plugins/notebook-source.ts';
import { site } from '../project.mjs';
import { docsPages } from '../src/lib/docs-pages.ts';
import { notebookUrl } from '../src/lib/share-links.ts';

const preview = (process.env.PREVIEW_ORIGIN || 'http://127.0.0.1:4321').replace(/\/$/, '');
const PNG_SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

function expectPng1200x630(buf: Buffer) {
  expect(buf.length).toBeGreaterThanOrEqual(24);
  expect(buf.subarray(0, 8)).toEqual(PNG_SIGNATURE);
  expect(buf.toString('ascii', 12, 16)).toBe('IHDR');
  expect(buf.readUInt32BE(16)).toBe(1200);
  expect(buf.readUInt32BE(20)).toBe(630);
}

function sharedDraft(html: string) {
  const json = html.match(/<script type="application\/json" id="shared-draft">(.*?)<\/script>/s)?.[1];
  return JSON.parse(json!);
}

/** GETs a page or file, whose status and cache headers must match. */
async function get(path: string, expected: { status?: number; browser?: string; edge?: string } = {}) {
  const response = await fetch(new URL(path, preview));
  expect
    .soft(
      {
        status: response.status,
        browser: response.headers.get('cache-control'),
        edge: response.headers.get('cloudflare-cdn-cache-control'),
      },
      path,
    )
    .toMatchObject({ status: 200, ...expected });
  return response;
}

const page = { browser: 'no-store', edge: 'public, max-age=300' };
const notebook = { browser: 'no-store', edge: 'public, max-age=300, stale-while-revalidate=86400' };
const uncached = { browser: 'no-store', edge: 'no-store' };

function estimatorHtml(html: string) {
  const start = html.indexOf('<div data-slot="estimator">');
  return html.slice(start, html.indexOf('</astro-island>', start));
}

async function fetchWithRetry(url: string, attempts = 30, delayMs = 250): Promise<Response> {
  let lastError: unknown;
  for (let i = 0; i < attempts; i++) {
    try {
      return await fetch(url);
    } catch (err) {
      lastError = err;
      await new Promise((r) => setTimeout(r, delayMs));
    }
  }
  throw lastError;
}

describe('docs Worker routes', () => {
  beforeAll(async () => {
    const res = await fetchWithRetry(`${preview}/`);
    expect(res.status).toBe(200);
  });

  it('serves the notebook homepage with browser no-store and edge cache headers', async () => {
    const html = await (await get('/', notebook)).text();
    expect(html).toContain('aria-label="Notebook sections"');
    expect(html).toContain('data-slot="notebook-canvas"');
    expect(html).toContain('data-slot="try-estimator"');
    const comparison = estimatorHtml(html).replace(/<[^>]*>/g, '');
    expect(comparison).toContain('Exact count 95 tokens');
    expect(comparison).toContain('268 characters ÷ 4 67 tokens');
    expect(comparison).toContain('28 tokens under (29%)');
    expect(comparison).toContain('1 token over (1%)');
    expect(html).toContain('href="/docs"');
    for (const [slug, section] of [
      ['images-by-size-and-detail', 'images'],
      ['audio-by-duration', 'audio'],
      ['video-by-frame-rate-and-resolution', 'video'],
    ]) {
      expect(html).toContain(`id="${slug}"`);
      expect(html).toContain(`href="/docs/modality#${section}"`);
    }
    expect(html).toContain(`property="og:image" content="${site}/og.png"`);
    expect(html).toContain(`name="twitter:image" content="${site}/og.png"`);
    expect(html).not.toContain('name="robots"');
  });

  it('indexes the notebook and docs at /llms.txt with absolute links to available Markdown', async () => {
    const response = await get('/llms.txt');
    expect(response.headers.get('content-type')).toContain('text/plain');
    const index = await response.text();
    expect(index).toMatch(/^# stopdividingbyfour\n\n> .+/);
    expect(index).toContain(`[Notebook](${site}/md)`);
    for (const { label, href, markdownHref } of docsPages) {
      expect(index).toContain(`[${label}](${site}${markdownHref ?? href})`);
    }
  });

  it('serves the full notebook source with snippets in both Markdown and MDX', async () => {
    const notebookMdx = readNotebook();
    expect(notebookMdx).not.toMatch(/^<<</m);

    for (const route of ['md', 'mdx']) {
      const res = await fetch(`${preview}/${route}`);
      expect(res.status).toBe(200);
      expect(await res.text()).toEqual(notebookMdx);
    }
  });

  it('serves the API references as Markdown and MDX', async () => {
    const source = async (path: string) => {
      const res = await fetch(`${preview}/docs/${path}`);
      expect(res.status).toBe(200);
      expect(res.headers.get('content-type')).toBe('text/markdown; charset=utf-8');
      return res.text();
    };
    const python = await source('python.md');
    expect(python).toContain('# Python API');
    expect(python).toContain('#### TextTokenizer.count_estimate');
    expect(python).toContain('```python\ndef count_estimate(');
    expect(python).toContain('Estimated token count for text');
    expect(await source('python.mdx')).toBe(python);

    const typescript = await source('typescript.md');
    expect(typescript).toContain('# JavaScript and TypeScript API');
    expect(typescript).toContain('stopdividingbyfour/node');
    expect(typescript).toContain('#### TextTokenizer.countEstimate');
    expect(typescript).toContain('```typescript\ncountEstimate(');
    expect(typescript.match(/const byName = new TextTokenizer/g)).toHaveLength(1);
    for (const path of ['typescript.mdx', 'ts.md', 'ts.mdx']) {
      expect(await source(path)).toBe(typescript);
    }
    expect((await fetch(`${preview}/docs/ruby.md`)).status).toBe(404);
  });

  it.each([
    ['/inference', '/docs/inference'],
    ['/inference/', '/docs/inference'],
    ['/api', '/docs'],
    ['/api/', '/docs'],
    ['/api/python', '/docs/python'],
    ['/api/python/', '/docs/python'],
    ['/api/typescript', '/docs/typescript'],
    ['/api/typescript/', '/docs/typescript'],
    ['/api/python.md', '/docs/python.md'],
    ['/api/typescript.mdx', '/docs/typescript.mdx'],
    ['/api/ts.md', '/docs/ts.md'],
    ['/api/examples/js-node.json', '/docs/examples/js-node.json'],
  ])('redirects %s to %s', async (from, to) => {
    const res = await fetch(`${preview}${from}`, { redirect: 'manual' });
    expect(res.status).toBe(301);
    expect(new URL(res.headers.get('location')!, preview).pathname).toBe(to);
  });

  it.each(docsPages)('serves $href with its cache policy, canonical URL and navigation', async ({ href }) => {
    const response = await get(href, page);
    expect(response.redirected).toBe(false);
    const html = await response.text();
    expect(html).toContain(`rel="canonical" href="${site}${href}"`);
    expect(html).toContain(`href="${href}" aria-current="page"`);
    for (const other of docsPages) expect(html).toContain(`href="${other.href}"`);
    const menu = html.match(/<nav [^>]*aria-label="On this page"[^>]*>(.*?)<\/nav>/s)?.[1] ?? '';
    expect(menu).toContain('href="#');
    for (const [, id] of html.matchAll(/<h2 [^>]*id="([^"]+)"/g)) {
      expect(menu).toContain(`href="#${id}"`);
    }
    expect(html).not.toContain('>On this page</p>');
    // `compressHTML` must keep the space when prose wraps right after a link or inline code.
    expect(html).not.toMatch(/<\/(?:a|code)>[a-z]/i);
    const redirect = await fetch(`${preview}${href}/?ref=test`, { redirect: 'manual' });
    expect(redirect.status).toBe(307);
    expect(new URL(redirect.headers.get('location')!, preview).href).toBe(`${preview}${href}?ref=test`);
  });

  it.each<[path: string, content: { has: string[]; lacks?: RegExp }]>([
    ['/docs', { has: ['pip install stopdividingbyfour', 'npm install stopdividingbyfour'] }],
    [
      '/docs/framing',
      {
        has: [
          'data-node-id="model-frame"',
          'data-node-id="assistant-turn"',
          'data-node-id="tool-frame"',
          'href="/docs/registry#schema"',
          'oai-compact',
          'assistant_extra',
          'estimate_responses',
          'estimateResponses',
        ],
      },
    ],
    [
      '/docs/modality',
      {
        has: [
          'data-slot="image-tokens"',
          'data-slot="audio-tokens"',
          'data-slot="video-tokens"',
          'count_video',
          'countVideo',
          'id="requests"',
        ],
      },
    ],
    [
      '/docs/registry',
      {
        has: [
          'data-node-id="registry"',
          'Hugging Face',
          'Local model lookup',
          'id="schema"',
          'provider-events-v3',
          'media-v3',
          'requests.responses',
          'oai-compact',
          'fit_sha256',
          'assignment.raw_text.fit',
          'href="/docs/framing#selection"',
          'id="custom"',
          'my-chat',
          'https://registry.stopdividingbyfour.com/v1/latest.json',
          'STOPDIVIDINGBYFOUR_OFFLINE',
        ],
      },
    ],
    [
      '/docs/training',
      {
        has: [
          'id="dataset"',
          'data-node-id="samples"',
          'id="distributions"',
          'All splits',
          'Text length by sample type',
          'Wikipedia languages',
          'Urdu',
          'id="splits"',
          'id="feature-selection"',
          'id="refits"',
          'id="arabic-experiment"',
          'Two extra counters',
          'id="features"',
          'id="pair_surprise"',
          'id="other_bytes"',
          'id="requests"',
          'id="training-math"',
          'katex-display',
        ],
      },
    ],
    [
      '/docs/inference',
      {
        has: [
          'id="extractor"',
          'data-node-id="estimate"',
          'id="simd"',
          'id="dispatch"',
          'id="estimate"',
          'pair_surprise',
        ],
      },
    ],
    [
      '/docs/python',
      {
        has: [
          'name="twitter:card" content="summary_large_image"',
          'aria-label="On this page"',
          'href="#TextTokenizer.count_estimate"',
        ],
        lacks: /href="\/docs\/typescript\/?#/,
      },
    ],
    [
      '/docs/typescript',
      {
        has: ['aria-label="On this page"', 'href="#TextTokenizer.countEstimate"', 'twoslash-popup-container'],
        lacks: /href="\/docs\/python\/?#/,
      },
    ],
  ])('%s has its own content', async (path, { has, lacks }) => {
    const html = await (await get(path)).text();
    for (const text of has) expect(html).toContain(text);
    if (lacks) expect(html).not.toMatch(lacks);
  });

  it('does not cache unknown docs pages', async () => {
    const unknown = await get('/docs/ruby', { status: 404 });
    expect(unknown.headers.get('cloudflare-cdn-cache-control') ?? '').not.toContain('max-age=300');
  });

  it('serves the alternative SDK examples in one static file per selection', async () => {
    const page = await fetch(`${preview}/docs/typescript`);
    const html = await page.text();
    const names = [...html.matchAll(/<api-example [^>]*data-name="([^"]+)"/g)].map((match) => match[1]);
    expect(names.length).toBeGreaterThan(0);
    expect(html.match(/<pre class="shiki notebook twoslash/g)).toHaveLength(names.length);
    for (const variant of ['ts-node', 'js-wasm', 'js-node']) {
      const response = await fetch(`${preview}/docs/examples/${variant}.json`);
      expect(response.status).toBe(200);
      const snippets = (await response.json()) as Record<string, string>;
      expect(Object.keys(snippets).sort()).toEqual(names.toSorted());
      for (const snippet of Object.values(snippets)) {
        expect(snippet).toContain('twoslash-popup-container');
        expect(snippet.includes('stopdividingbyfour/node')).toBe(variant.endsWith('-node'));
      }
    }
  });

  it('serves a 1200x630 Open Graph PNG with edge caching', async () => {
    const res = await fetch(`${preview}/og.png`);
    expect(res.status).toBe(200);
    expect(res.headers.get('cloudflare-cdn-cache-control')).toBe('public, max-age=86400');
    expectPng1200x630(Buffer.from(await res.arrayBuffer()));
  });

  it('opens deduplicated shares in the notebook and preserves their Open Graph PNG', async () => {
    const text = `</script><script>example</script> & こんにちは\n${crypto.randomUUID()}`;
    const create = (locale?: string) =>
      fetch(`${preview}/api/shares`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ text, model: 'gpt-5', locale }),
      });
    const [first, second] = await Promise.all([create(), create('en')]);
    expect(first.status).toBe(201);
    expect(second.status).toBe(first.status);
    const { id } = (await first.json()) as { id: string };
    expect(id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
    expect(await second.json()).toEqual({ id });

    await get(`/s/${id}`, { status: 404 });
    const link = notebookUrl(new URL(preview), id);
    expect(link.href).toBe(`${preview}/?state=${id}#try`);
    const shareHtml = await (await get(link.href, notebook)).text();
    expect(shareHtml).toContain('id="try"');
    expect(shareHtml).toContain('data-slot="try-estimator"');
    expect(shareHtml).toContain('href="#why"');
    expect(new URL('#why', link).search).toBe(`?state=${id}`);
    expect(shareHtml).not.toContain('<script>example</script>');
    expect(sharedDraft(shareHtml)).toMatchObject({ text, model: 'gpt-5' });
    expect(shareHtml).toContain(`rel="canonical" href="${site}/?state=${id}"`);
    expect(shareHtml).toContain(`property="og:url" content="${site}/?state=${id}"`);
    expect(shareHtml).toContain(`property="og:image" content="${site}/s/${id}/og.png"`);
    expect(shareHtml).toContain(`name="twitter:image" content="${site}/s/${id}/og.png"`);
    expect(shareHtml).toContain('name="robots" content="noindex, follow"');
    const plain = await (await fetch(`${preview}/?utm_source=test`)).text();
    expect(plain).not.toContain('id="shared-draft"');
    expect(plain).not.toContain(id);
    expect(plain).not.toContain('name="robots"');

    const ogRes = await fetch(`${preview}/s/${id}/og.png`);
    expect(ogRes.status).toBe(200);
    expect(ogRes.headers.get('cloudflare-cdn-cache-control')).toBe('public, max-age=86400');
    expectPng1200x630(Buffer.from(await ogRes.arrayBuffer()));
  });

  it('renders the shared text, model and exact count before hydration', async () => {
    const text = 'Count tokens in any language. <b>&amp;</b>';
    const response = await fetch(`${preview}/api/shares`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ text, model: 'gpt-4o' }),
    });
    expect(response.status).toBe(201);
    const { id } = (await response.json()) as { id: string };
    const [shared, home] = await Promise.all(
      [`/?state=${id}`, '/'].map(async (path) => (await get(path, notebook)).text()),
    );

    const { exactTokens } = sharedDraft(shared!);
    expect(exactTokens).toBeGreaterThan(0);
    const estimator = estimatorHtml(shared!);
    expect(estimator).toContain('>Count tokens in any language. &lt;b&gt;&amp;amp;&lt;/b&gt;</textarea>');
    // React Aria switches the hidden form control to an input for large collections.
    expect(estimator).toMatch(/<button[^>]*aria-label="Model"[^>]*>(?:<span[^>]*>)+gpt-4o<\/span>/);
    expect(estimator.replace(/<[^>]*>/g, '')).toContain(`Exact count ${exactTokens} tokens`);

    // Only the estimator and the share's metadata differ from the prerendered notebook.
    const rest = (html: string) => html.slice(html.indexOf('<body')).replace(estimatorHtml(html), '');
    expect(rest(shared!)).toBe(rest(home!));
    // Astro numbers React's ID prefixes separately in the island and the notebook around it.
    const ids = Array.from(shared!.matchAll(/ id="([^"]+)"/g), ([, value]) => value);
    expect(ids.filter((value, index) => ids.indexOf(value) !== index)).toEqual([]);
  });

  it('does not serve the shared estimator on its own', async () => {
    await get('/notebook/estimator', { status: 404, ...uncached });
  });

  it('serves inline drafts without indexing or reflecting their text into metadata', async () => {
    const link = new URL('/?model=gpt-5#try', preview);
    const text = 'draft-' + crypto.randomUUID();
    link.searchParams.set('text', text);
    const response = await fetch(link);
    expect(response.status).toBe(200);
    expect(response.headers.get('cloudflare-cdn-cache-control')).toBe('no-store');
    const html = await response.text();
    expect(html).toContain('name="referrer" content="strict-origin"');
    expect(html).toContain('name="robots" content="noindex, follow"');
    expect(html).not.toContain(text);
    expect(html).not.toContain('id="shared-draft"');
  });

  it('loads the saved exact count for the notebook comparison', async () => {
    const response = await fetch(`${preview}/api/shares`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ text: 'Count tokens in any language.', model: 'gpt-5' }),
    });
    expect(response.status).toBe(201);
    const { id } = (await response.json()) as { id: string };
    const html = await (await fetch(`${preview}/?state=${id}#why`)).text();
    expect(sharedDraft(html)).toEqual({ text: 'Count tokens in any language.', model: 'gpt-5', exactTokens: 6 });
  });

  it.each(['/?state=', '/?state=bad', '/?state=bad&state=other', `/?state=${crypto.randomUUID()}`])(
    'returns 404 with no-store headers for %s',
    async (path) => {
      await get(path, { status: 404, ...uncached });
    },
  );

  it('renders multilingual draft text and emoji with local fonts', async () => {
    const res = await fetch(`${preview}/api/shares/og.png`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        text: 'こんにちは世界！ 안녕하세요 مرحبا بالعالم 你好 ☕ ♫ 🐦‍🔥 🧑‍🚀',
        model: 'grok-4.7-latest',
        locale: 'en',
      }),
    });
    expect(res.status).toBe(200);
    expect(res.headers.get('content-type')).toBe('image/png');
    expect(res.headers.has('X-Missing-Glyphs')).toBe(false);
    expect(res.headers.get('cache-control')).toBe('no-store');
    expectPng1200x630(Buffer.from(await res.arrayBuffer()));
  });

  it('draws draft characters outside the bundled fonts as placeholders', async () => {
    const [first, second] = await Promise.all(
      ['Ꭰ', 'Ꭱ'].map(async (text) => {
        const res = await fetch(`${preview}/api/shares/og.png`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ text, model: 'gpt-5', locale: 'en' }),
        });
        expect(res.status).toBe(200);
        expect(res.headers.get('X-Missing-Glyphs')).toBe('1');
        return Buffer.from(await res.arrayBuffer());
      }),
    );
    expect(first!.equals(second!)).toBe(true);
  });

  it('counts exactly where a public tokenizer exists', async () => {
    for (const [model, result] of [
      ['gpt-5', { status: 'counted', tokens: 4 }],
      ['claude-sonnet-5-5', { status: 'unsupported' }],
    ] as const) {
      const res = await fetch(`${preview}/api/exact-count`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ text: 'Hello, world!', model }),
      });
      expect(res.status).toBe(200);
      expect(res.headers.get('cache-control')).toBe('no-store');
      expect(await res.json()).toEqual(result);
    }
  });

  it('rejects cross-origin POST /api/exact-count, /api/shares and /api/shares/og.png requests', async () => {
    for (const path of ['/api/exact-count', '/api/shares', '/api/shares/og.png']) {
      const res = await fetch(`${preview}${path}`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Origin: 'https://example.com',
        },
        body: JSON.stringify({ text: 'hello', model: 'gpt-5', locale: 'en' }),
      });
      expect(res.status).toBe(403);
    }
  });
});
