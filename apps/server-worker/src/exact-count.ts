import type { ExactCountRequest, ExactCountResult } from '@stopdividingbyfour/tokenizer-contract';
import { z } from 'zod';

const COUNT_TIMEOUT_MS = 25_000;

const countResponse = z.object({ mode: z.literal('exact'), count: z.int().nonnegative() });

// The server answers these when it does not know the model or has no exact tokenizer for it.
const UNSUPPORTED = new Set([404, 422]);

/** Translates the server's HTTP answers into the contract. `fetch` resolves to `undefined` when the server stops. */
export async function countExact(
  server: { fetch(request: Request): Promise<Response | undefined> },
  request: ExactCountRequest,
): Promise<ExactCountResult> {
  try {
    const response = await server.fetch(
      new Request('http://container/count', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ ...request, mode: 'exact' }),
        signal: AbortSignal.timeout(COUNT_TIMEOUT_MS),
      }),
    );
    if (response?.ok) return { status: 'counted', tokens: countResponse.parse(await response.json()).count };
    await response?.body?.cancel();
    if (response && UNSUPPORTED.has(response.status)) return { status: 'unsupported' };
    console.error({ message: 'count failed', status: response?.status });
  } catch (error) {
    console.error({ message: 'count failed', error: String(error) });
  }
  return { status: 'failed' };
}
