import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { exactCounter } from '../../lib/exact-count';
import { noStore, readShareRequest } from '../../lib/share-request';
import { shares } from '../../lib/share-store';

// The share is still created without a count. Its social image then asks for one again and saves it.
const LIMITS = { startupWaitMs: 3000, timeoutMs: 3000 };

export const POST: APIRoute = async (context) => {
  const draft = await readShareRequest(context, env.SHARE_WRITES);
  if (draft instanceof Response) return draft;
  const result = await exactCounter.count(draft.input, LIMITS);
  const exactTokens = result.status === 'counted' ? result.tokens : null;
  const { id, created } = await shares.create({ ...draft.input, exactTokens });
  return Response.json({ id }, { status: created ? 201 : 200, headers: noStore });
};
