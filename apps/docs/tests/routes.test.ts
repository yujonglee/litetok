import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { site } from '../project.mjs';

const docsDir = fileURLToPath(new URL('..', import.meta.url));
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
    const res = await fetch(`${preview}/`);
    expect(res.status).toBe(200);
    expect(res.headers.get('cache-control')).toBe('no-store');
    expect(res.headers.get('cloudflare-cdn-cache-control')).toBe('public, max-age=300');

    const html = await res.text();
    expect(html).toContain('aria-controls="header-sections" aria-expanded="true"');
    expect(html).toContain('aria-controls="header-sdk" aria-expanded="false"');
    expect(html).toContain('data-slot="notebook-canvas"');
    expect(html).toContain('data-slot="try-estimator"');
    expect(html).toContain('href="/docs/"');
    expect(html).toContain(`property="og:image" content="${site}/og.png"`);
    expect(html).toContain(`name="twitter:image" content="${site}/og.png"`);
    expect(html).not.toContain('name="robots"');
  });

  it('serves raw markdown and MDX endpoints matching _notebook.mdx', async () => {
    const notebookMdx = await readFile(join(docsDir, 'src/pages/_notebook.mdx'));

    for (const route of ['md', 'mdx']) {
      const res = await fetch(`${preview}/${route}`);
      expect(res.status).toBe(200);
      expect(Buffer.from(await res.arrayBuffer())).toEqual(notebookMdx);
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

  it.each(['python', 'typescript'])('keeps %s Registry.fetch in sync with Rust offline mode', async (language) => {
    const rule = await readFile(join(docsDir, '../../crates/stopdividingbyfour-providers/src/offline.md'), 'utf8');
    const markdown = await (await fetch(`${preview}/docs/${language}.md`)).text();
    const entry = markdown.split('#### Registry.fetch\n')[1]?.split('\n#')[0];
    expect(entry).toContain(rule.trim());

    const html = await (await fetch(`${preview}/docs/${language}`)).text();
    const section = html.split('id="Registry.fetch"')[1]?.split('<h4')[0];
    expect(section?.replace(/<[^>]+>/g, '')).toContain(rule.trim().replaceAll('`', ''));
  });

  it('redirects old API reference URLs to their docs equivalents', async () => {
    const pages = ['', '/python', '/typescript'];
    const files = ['/python.md', '/typescript.mdx', '/ts.md', '/examples/js-node.json'];
    for (const path of [...pages, ...pages.map((page) => page + '/'), ...files]) {
      const res = await fetch(`${preview}/api${path}`, { redirect: 'manual' });
      expect(res.status, path).toBe(301);
      const destination = new URL(res.headers.get('location')!, preview);
      expect(destination.pathname).toBe(`/docs${path}${pages.includes(path) ? '/' : ''}`);
    }
  });

  it('serves the docs home, model registry and both SDK references with shared navigation', async () => {
    const page = async (path: string) => {
      const res = await fetch(`${preview}${path}`);
      expect(res.status).toBe(200);
      expect(res.headers.get('cache-control')).toBe('no-store');
      expect(res.headers.get('cloudflare-cdn-cache-control')).toBe('public, max-age=300');
      const html = await res.text();
      const canonical = path.replace(/\/?$/, '/');
      expect(html).toContain(`rel="canonical" href="${site}${canonical}"`);
      expect(html).toContain(`href="${canonical}" aria-current="page"`);
      for (const href of ['/docs/', '/docs/registry/', '/docs/python/', '/docs/typescript/']) {
        expect(html).toContain(`href="${href}"`);
      }
      return html;
    };
    const home = await page('/docs');
    expect(home).toContain('pip install stopdividingbyfour');
    expect(home).toContain('npm install stopdividingbyfour');
    const registry = await page('/docs/registry/');
    expect(registry).toContain('https://registry.stopdividingbyfour.com/v1/latest.json');
    expect(registry).toContain('STOPDIVIDINGBYFOUR_OFFLINE');
    const python = await page('/docs/python/');
    expect(python).toContain('name="twitter:card" content="summary_large_image"');
    expect(python).toContain('aria-controls="header-sections" aria-expanded="true"');
    expect(python).toContain('href="#TextTokenizer.count_estimate"');
    expect(python).not.toMatch(/href="\/docs\/typescript\/?#/);
    const typescript = await page('/docs/typescript');
    expect(typescript).toContain('aria-controls="header-sections" aria-expanded="true"');
    expect(typescript).toContain('href="#TextTokenizer.countEstimate"');
    expect(typescript).not.toMatch(/href="\/docs\/python\/?#/);
    expect(typescript).toContain('twoslash-popup-container');

    const unknown = await fetch(`${preview}/docs/ruby`);
    expect(unknown.status).toBe(404);
    expect(unknown.headers.get('cloudflare-cdn-cache-control') ?? '').not.toContain('max-age=300');
  });

  it('serves the alternative SDK examples in one static file per selection', async () => {
    const page = await fetch(`${preview}/docs/typescript/`);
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

    const legacy = await fetch(`${preview}/s/${id}`, { redirect: 'manual' });
    expect(legacy.status).toBe(301);
    const link = new URL(legacy.headers.get('location')!, preview);
    expect(link.href).toBe(`${preview}/?state=${id}#try`);
    const shareRes = await fetch(link);
    expect(shareRes.status).toBe(200);
    expect(shareRes.headers.get('cache-control')).toBe('no-store');
    expect(shareRes.headers.get('cloudflare-cdn-cache-control')).toBe('public, max-age=300');

    const shareHtml = await shareRes.text();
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

  it.each(['/s/nonexistent', '/?state=', '/?state=bad', '/?state=bad&state=other', `/?state=${crypto.randomUUID()}`])(
    'returns 404 with no-store headers for %s',
    async (path) => {
      const res = await fetch(`${preview}${path}`);
      expect(res.status).toBe(404);
      expect(res.headers.get('cache-control')).toBe('no-store');
      expect(res.headers.get('cloudflare-cdn-cache-control')).toBe('no-store');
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
