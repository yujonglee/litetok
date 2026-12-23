import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { z } from 'zod';
import { exactCounter } from '../../lib/exact-count';
import { hostedProvider } from '../../lib/model-estimates';
import { noStore, readShareRequest } from '../../lib/share-request';
import { shares } from '../../lib/share-store';

// Reports a starting server quickly, so the page can say so and ask again.
const LIMITS = { startupWaitMs: 2000, timeoutMs: 30_000 };
const savedShare = z.object({ shareId: z.uuid().optional().catch(undefined) });

export const POST: APIRoute = async (context) => {
  const draft = await readShareRequest(context, env.EXACT_COUNTS);
  if (draft instanceof Response) return draft;
  const result = await exactCounter.count(draft.input, LIMITS);
  // A Grok share can be created while the tokenizer is still starting. Only the author-side
  // request can finish its count, since opening a saved image cannot send text to xAI.
  const { shareId } = savedShare.parse(draft.body);
  if (shareId && result.status === 'counted' && hostedProvider(draft.input.model)) {
    await shares.setExactTokens(shareId, result.tokens, draft.input);
  }
  return Response.json(result, { status: result.status === 'failed' ? 503 : 200, headers: noStore });
};
