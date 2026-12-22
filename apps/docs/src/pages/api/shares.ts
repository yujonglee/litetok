import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { exactCounter } from '../../lib/exact-count';
import { noStore, readShareRequest } from '../../lib/share-request';
import { shares } from '../../lib/share-store';

// The share is still created without a count. Its social image then asks for one again and saves it.
const COUNT_TIMEOUT_MS = 3000;

export const POST: APIRoute = async (context) => {
  const draft = await readShareRequest(context, env.SHARE_WRITES);
  if (draft instanceof Response) return draft;
  const exactTokens = await exactCounter
    .count(draft.input, AbortSignal.timeout(COUNT_TIMEOUT_MS))
    .catch((error: unknown) => {
      console.error(error);
      return null;
    });
  const id = await shares.create({ ...draft.input, exactTokens });
  return Response.json({ id }, { status: 201, headers: noStore });
};
