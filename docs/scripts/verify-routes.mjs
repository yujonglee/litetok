import assert from 'node:assert/strict';
import { cp, existsSync } from 'node:fs';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { pagesUrl, repo } from '../project.mjs';

const cpAsync = promisify(cp);
const docsDir = fileURLToPath(new URL('..', import.meta.url));
const workspaceRoot = resolve(docsDir, '..');

const site = process.env.PAGES_SITE || new URL(pagesUrl).origin;
const base = process.env.PAGES_BASE || `/${repo}`;
const origin = process.env.PREVIEW_ORIGIN || 'http://127.0.0.1:4321';
const preview = `${origin}${base}`;

const PNG_SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

function assertPng1200x630(buf, label) {
  assert.ok(buf.length >= 24, `${label}: PNG too short (${buf.length} bytes)`);
  assert.deepEqual(buf.subarray(0, 8), PNG_SIGNATURE, `${label}: invalid PNG signature`);
  assert.equal(buf.toString('ascii', 12, 16), 'IHDR', `${label}: missing IHDR chunk`);
  assert.equal(buf.readUInt32BE(16), 1200, `${label}: expected width 1200`);
  assert.equal(buf.readUInt32BE(20), 630, `${label}: expected height 630`);
}

async function fetchWithRetry(url, init, attempts = 30, delayMs = 250) {
  let lastError;
  for (let i = 0; i < attempts; i++) {
    try {
      return await fetch(url, init);
    } catch (err) {
      lastError = err;
      await new Promise((r) => setTimeout(r, delayMs));
    }
  }
  throw lastError;
}

const exportDir = process.env.PAGES_OUT ? resolve(workspaceRoot, process.env.PAGES_OUT) : null;
if (exportDir) {
  const relFromExportToWorkspace = relative(exportDir, workspaceRoot);
  const relFromExportToDocs = relative(exportDir, docsDir);
  const containsWorkspace = relFromExportToWorkspace === '' || !relFromExportToWorkspace.startsWith('..');
  const containsDocs = relFromExportToDocs === '' || !relFromExportToDocs.startsWith('..');
  assert.equal(
    containsWorkspace || containsDocs,
    false,
    `PAGES_OUT (${exportDir}) must not point to or contain the workspace or docs directory`,
  );
}
const outDir = exportDir ?? (await mkdtemp(join(tmpdir(), 'stopdividingbyfour-pages-')));

try {
  const assetsSrc = join(docsDir, '.cloudflare/output/v1/workers/default/assets', base.replace(/^\//, ''));
  assert.ok(existsSync(assetsSrc), `Missing built Worker assets at ${assetsSrc}`);
  if (exportDir) await rm(exportDir, { recursive: true, force: true });
  await cpAsync(assetsSrc, outDir, { recursive: true });

  for (const route of ['', 'md', 'mdx', 'og.png']) {
    const res = await fetchWithRetry(`${preview}/${route}`);
    assert.equal(res.status, 200, `GET ${preview}/${route} failed with ${res.status}`);
    if (route === '') {
      assert.equal(res.headers.get('cache-control'), 'no-store', `GET ${preview}/ must set Cache-Control: no-store`);
      assert.equal(
        res.headers.get('cloudflare-cdn-cache-control'),
        'public, max-age=300',
        `GET ${preview}/ must set Cloudflare-CDN-Cache-Control: public, max-age=300`,
      );
    }
    const body = Buffer.from(await res.arrayBuffer());
    await writeFile(join(outDir, route || 'index.html'), body);
  }

  const indexHtml = await readFile(join(outDir, 'index.html'), 'utf8');
  assert.ok(indexHtml.includes('data-slot="notebook-canvas"'), 'index.html missing notebook-canvas');
  assert.ok(
    indexHtml.includes(`property="og:image" content="${site}${base}/og.png"`),
    'index.html missing expected og:image',
  );

  assertPng1200x630(await readFile(join(outDir, 'og.png')), 'og.png');
  assert.equal(existsSync(join(outDir, 'readme')), false, 'pages/readme must not exist');
  assert.equal(existsSync(join(outDir, 'data')), false, 'pages/data must not exist');

  const notebookMdx = await readFile(join(docsDir, 'src/pages/_notebook.mdx'));
  assert.deepEqual(await readFile(join(outDir, 'md')), notebookMdx, 'pages/md must match _notebook.mdx');
  assert.deepEqual(await readFile(join(outDir, 'mdx')), notebookMdx, 'pages/mdx must match _notebook.mdx');

  const shareRes = await fetch(`${preview}/api/shares`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ text: '<script>example</script>', tokenizer: 'o200k_base', locale: 'en' }),
  });
  assert.equal(shareRes.status, 201, `POST /api/shares failed with ${shareRes.status}`);
  const { id } = await shareRes.json();
  assert.equal(typeof id, 'string', 'POST /api/shares did not return a string id');
  assert.ok(id.length > 0, 'POST /api/shares returned an empty id');

  const sharePageRes = await fetch(`${preview}/s/${id}`);
  assert.equal(sharePageRes.status, 200, `GET /s/${id} failed with ${sharePageRes.status}`);
  assert.equal(sharePageRes.headers.get('cache-control'), 'no-store', `GET /s/${id} must set Cache-Control: no-store`);
  assert.equal(
    sharePageRes.headers.get('cloudflare-cdn-cache-control'),
    'public, max-age=300',
    `GET /s/${id} must set Cloudflare-CDN-Cache-Control: public, max-age=300`,
  );
  const shareHtml = await sharePageRes.text();
  assert.ok(shareHtml.includes('&lt;script&gt;example&lt;/script&gt;'), 'share HTML did not escape script tag');
  assert.ok(shareHtml.includes('o200k_base'), 'share HTML missing selected tokenizer');
  assert.equal(shareHtml.includes('data-slot="cell-run-button"'), false, 'share HTML must not include runnable cells');
  assert.ok(
    shareHtml.includes(`property="og:image" content="${site}${base}/s/${id}/og.png"`),
    'share HTML missing expected og:image',
  );

  const shareOgRes = await fetch(`${preview}/s/${id}/og.png`);
  assert.equal(shareOgRes.status, 200, `GET /s/${id}/og.png failed with ${shareOgRes.status}`);
  assert.equal(
    shareOgRes.headers.get('cloudflare-cdn-cache-control'),
    'public, max-age=86400',
    `GET /s/${id}/og.png must set Cloudflare-CDN-Cache-Control: public, max-age=86400`,
  );
  assertPng1200x630(Buffer.from(await shareOgRes.arrayBuffer()), `/s/${id}/og.png`);

  const missingShareRes = await fetch(`${preview}/s/nonexistent`);
  assert.equal(missingShareRes.status, 404, `GET /s/nonexistent failed with ${missingShareRes.status}`);
  assert.equal(
    missingShareRes.headers.get('cache-control'),
    'no-store',
    'GET /s/nonexistent must set Cache-Control: no-store',
  );
  assert.equal(
    missingShareRes.headers.get('cloudflare-cdn-cache-control'),
    'no-store',
    'GET /s/nonexistent must set Cloudflare-CDN-Cache-Control: no-store',
  );

  console.log(`Verified Worker routes at ${preview}${exportDir ? ` and exported Pages mirror to ${exportDir}` : ''}`);
} finally {
  if (!exportDir) await rm(outDir, { recursive: true, force: true });
}
