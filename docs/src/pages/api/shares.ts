import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { tokenizers } from 'stopdividingbyfour/wasm';
import { shares } from '../../lib/share-store';
import { MAX_TEXT_BYTES, readBoundedJson, shareInputFrom } from '../../lib/shares';

// JSON escaping can expand control characters up to 6x (\u00XX), so bound the body above worst-case encoded text.
const MAX_BODY_BYTES = MAX_TEXT_BYTES * 6 + 1024;

// The static GitHub Pages mirror submits its shares to the Worker too.
const pagesOrigin = new URL(__NOTEBOOK_PROJECT__.pagesUrl).origin;
const headers = {
  'Access-Control-Allow-Origin': pagesOrigin,
  'Access-Control-Allow-Methods': 'POST',
  'Access-Control-Allow-Headers': 'Content-Type',
  'Cache-Control': 'no-store',
};

export const OPTIONS: APIRoute = () => new Response(null, { status: 204, headers });

export const POST: APIRoute = async ({ request, url, clientAddress }) => {
  const origin = request.headers.get('Origin');
  if (origin && origin !== url.origin && origin !== pagesOrigin) return new Response(null, { status: 403 });
  if (request.headers.get('Content-Type')?.split(';')[0] !== 'application/json') {
    return new Response(null, { status: 415, headers });
  }
  const { success } = await env.SHARE_WRITES.limit({ key: clientAddress });
  if (!success) return new Response(null, { status: 429, headers });

  const body = await readBoundedJson(request, MAX_BODY_BYTES);
  if (body.status === 'too_large') return new Response(null, { status: 413, headers });
  if (body.status === 'invalid') return new Response(null, { status: 400, headers });

  const input = shareInputFrom(body.value, tokenizers());
  if (!input) return new Response(null, { status: 400, headers });
  const id = await shares.create(input);
  return Response.json({ id }, { status: 201, headers });
};
