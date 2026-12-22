import { tokenizerForModel } from './model-estimates';
import { MAX_TEXT_BYTES, readBoundedJson, shareInputFrom, type TextShareInput } from './shares';

// JSON escaping can expand control characters up to 6x (\u00XX), so bound the body above worst-case encoded text.
const MAX_BODY_BYTES = MAX_TEXT_BYTES * 6 + 1024;

export const noStore = { 'Cache-Control': 'no-store' };

const reject = (status: number) => new Response(null, { status, headers: noStore });

/** Reads the share draft from a same-origin JSON request, or returns the response that rejects it. */
export async function readShareRequest(
  { request, url, clientAddress }: { request: Request; url: URL; clientAddress: string },
  limiter?: RateLimit,
): Promise<{ input: TextShareInput; body: unknown } | Response> {
  const origin = request.headers.get('Origin');
  if (origin && origin !== url.origin) return reject(403);
  if (request.headers.get('Content-Type')?.split(';')[0] !== 'application/json') return reject(415);
  if (limiter && !(await limiter.limit({ key: clientAddress })).success) return reject(429);

  const body = await readBoundedJson(request, MAX_BODY_BYTES);
  if (body.status === 'too_large') return reject(413);
  if (body.status === 'invalid') return reject(400);
  const input = shareInputFrom(body.value, tokenizerForModel);
  return input ? { input, body: body.value } : reject(400);
}
