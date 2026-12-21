import type { APIRoute } from 'astro';
import { tokenizers } from 'stopdividingbyfour/wasm';
import { MAX_TEXT_BYTES, readBoundedJson, shareInputFrom } from '../../../lib/shares';
import { socialImage } from '../../../lib/social-image';

const MAX_BODY_BYTES = MAX_TEXT_BYTES * 6 + 1024;
const headers = { 'Cache-Control': 'no-store' };

export const POST: APIRoute = async ({ request, url }) => {
  const origin = request.headers.get('Origin');
  if (origin && origin !== url.origin) return new Response(null, { status: 403 });
  if (request.headers.get('Content-Type')?.split(';')[0] !== 'application/json') {
    return new Response(null, { status: 415, headers });
  }

  const body = await readBoundedJson(request, MAX_BODY_BYTES);
  if (body.status === 'too_large') return new Response(null, { status: 413, headers });
  if (body.status === 'invalid') return new Response(null, { status: 400, headers });

  const input = shareInputFrom(body.value, tokenizers());
  if (!input) return new Response(null, { status: 400, headers });

  return socialImage({ text: input.text, tokenizer: input.tokenizer, createdAt: new Date().toISOString() }, 'no-store');
};
