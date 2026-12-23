import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { shareCounter } from '../../lib/exact-count';
import { hostedProvider } from '../../lib/model-estimates';
import { noStore, readShareRequest } from '../../lib/share-request';
import { shares } from '../../lib/share-store';

// Shares survive a failed count. Only local tokenizers may retry when a reader loads the image.
const LIMITS = { startupWaitMs: 3000, timeoutMs: 3000 };

export const POST: APIRoute = async (context) => {
  const draft = await readShareRequest(context, env.SHARE_WRITES);
  if (draft instanceof Response) return draft;
  const result = await shareCounter.count(draft.input, LIMITS);
  const exactTokens = result.status === 'counted' ? result.tokens : null;
  const saved = await shares.create({ ...draft.input, exactTokens });
  const response = hostedProvider(draft.input.model) ? saved : { id: saved.id };
  return Response.json(response, { status: 201, headers: noStore });
};
