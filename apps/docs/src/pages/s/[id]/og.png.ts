import type { APIRoute } from 'astro';
import { exactCounter } from '../../../lib/exact-count';
import { noStore } from '../../../lib/share-request';
import type { Share } from '../../../lib/shares';
import { shares } from '../../../lib/share-store';
import { socialImage } from '../../../lib/social-image';

const COUNT_TIMEOUT_MS = 10_000;

async function savedOrNewCount(share: Share): Promise<number | null> {
  if (share.exactTokens !== null) return share.exactTokens;
  const exactTokens = await exactCounter.count(share, AbortSignal.timeout(COUNT_TIMEOUT_MS));
  if (exactTokens !== null) {
    // The count is still good for this image when it cannot be saved.
    await shares.setExactTokens(share.id, exactTokens).catch(console.error);
  }
  return exactTokens;
}

export const GET: APIRoute = async ({ params, cache }) => {
  const share = await shares.get(params.id!);
  if (!share) return new Response(null, { status: 404, headers: noStore });
  try {
    return await socialImage({ ...share, exactTokens: await savedOrNewCount(share) });
  } catch (error) {
    console.error(error);
    // Do not keep the fallback card once the count is available again.
    cache.set(false);
    const response = await socialImage(share);
    response.headers.set('Cache-Control', 'no-store');
    return response;
  }
};
