import type { APIRoute } from 'astro';
import { env } from 'cloudflare:workers';
import { exactCounter } from '../../lib/exact-count';
import type { ExactCountResponse } from '../../lib/share-queries';
import { noStore, readShareRequest } from '../../lib/share-request';

// Longer than the server Worker waits for its container to start.
const TIMEOUT_MS = 30_000;

export const POST: APIRoute = async (context) => {
  const draft = await readShareRequest(context, env.EXACT_COUNTS);
  if (draft instanceof Response) return draft;
  try {
    const tokens = await exactCounter.count(draft.input, AbortSignal.timeout(TIMEOUT_MS));
    return Response.json({ tokens } satisfies ExactCountResponse, { headers: noStore });
  } catch (error) {
    console.error(error);
    return new Response(null, { status: 503, headers: noStore });
  }
};
