import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { exactCounter } from '../../lib/exact-count';
import { noStore, readShareRequest } from '../../lib/share-request';

// Reports a starting server quickly, so the page can say so and ask again.
const LIMITS = { startupWaitMs: 2000, timeoutMs: 30_000 };

export const POST: APIRoute = async (context) => {
  const draft = await readShareRequest(context, env.EXACT_COUNTS);
  if (draft instanceof Response) return draft;
  const result = await exactCounter.count(draft.input, LIMITS);
  return Response.json(result, { status: result.status === 'failed' ? 503 : 200, headers: noStore });
};
