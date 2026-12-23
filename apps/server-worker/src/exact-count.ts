import type { ExactCountRequest, ExactCountResult } from '@stopdividingbyfour/tokenizer-contract';
import { z } from 'zod';

// Allow the server's 20 s provider timeout to fire before the RPC deadline and 30 s drain.
const COUNT_TIMEOUT_MS = 25_000;
// The RPC needs the whole JSON document. Keep its previous limit now that HTTP streams.
const MAX_GROK_RESPONSE_BYTES = 16 << 20;

const countResponse = z.object({ mode: z.literal('exact'), count: z.int().nonnegative() });
const grokResponse = z.object({
  token_ids: z.array(
    z.object({ token_id: z.int().nonnegative(), token_bytes: z.array(z.int().min(0).max(255)).nonempty() }),
  ),
});

async function readGrokResponse(response: Response): Promise<unknown> {
  if (!response.body) return null;
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let remaining = MAX_GROK_RESPONSE_BYTES;
  let json = '';
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return JSON.parse(json + decoder.decode());
      remaining -= value.byteLength;
      if (remaining < 0) {
        await reader.cancel();
        return null;
      }
      json += decoder.decode(value, { stream: true });
    }
  } finally {
    reader.releaseLock();
  }
}

// Tokens can split a UTF-8 character. Check the bytes before accepting a count for a saved share.
function grokCount(body: unknown, text: string): ExactCountResult {
  const result = grokResponse.safeParse(body);
  if (!result.success) return { status: 'failed' };
  const bytes = new TextEncoder().encode(text);
  let offset = 0;
  for (const token of result.data.token_ids) {
    for (const byte of token.token_bytes) {
      if (byte !== bytes[offset++]) return { status: 'failed' };
    }
  }
  if (offset !== bytes.length) return { status: 'failed' };
  return { status: 'counted', tokens: result.data.token_ids.length };
}

/** Translates the server's HTTP answers into the contract. `fetch` resolves to `undefined` when the server stops. */
export async function countExact(
  server: { fetch(request: Request): Promise<Response | undefined> },
  request: ExactCountRequest,
): Promise<ExactCountResult> {
  try {
    const grok = request.passthrough === 'grok';
    const path = grok ? '/v1/passthrough/tokenize-text' : '/count';
    const body = grok ? { model: request.model, text: request.text } : { ...request, mode: 'exact' };
    const response = await server.fetch(
      new Request(`http://container${path}`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
        signal: AbortSignal.timeout(COUNT_TIMEOUT_MS),
      }),
    );
    if (response?.ok) {
      if (grok) return grokCount(await readGrokResponse(response), request.text);
      const data: unknown = await response.json();
      return { status: 'counted', tokens: countResponse.parse(data).count };
    }
    await response?.body?.cancel();
    // A missing route returns 404. Only /count uses 422 for an unavailable tokenizer.
    if (
      response &&
      response.headers.get('x-token-count-engine') !== 'passthrough' &&
      (response.status === 404 || (!grok && response.status === 422))
    ) {
      return { status: 'unsupported' };
    }
    console.error({ message: 'count failed', status: response?.status });
  } catch (error) {
    console.error({ message: 'count failed', error: String(error) });
  }
  return { status: 'failed' };
}
