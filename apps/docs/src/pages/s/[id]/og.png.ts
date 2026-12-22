import type { APIRoute } from 'astro';
import { exactCounter } from '../../../lib/exact-count';
import { noStore } from '../../../lib/share-request';
import { shares } from '../../../lib/share-store';
import { socialImage } from '../../../lib/social-image';

const COUNT_TIMEOUT_MS = 10_000;

export const GET: APIRoute = async ({ params, cache }) => {
  const share = await shares.get(params.id!);
  if (!share) return new Response(null, { status: 404, headers: noStore });
  try {
    const exactTokens = share.exactTokens ?? (await exactCounter.count(share, AbortSignal.timeout(COUNT_TIMEOUT_MS)));
    return await socialImage({ ...share, exactTokens });
  } catch (error) {
    console.error(error);
    // Do not keep the fallback card once the count is available again.
    cache.set(false);
    const response = await socialImage(share);
    response.headers.set('Cache-Control', 'no-store');
    return response;
  }
};
