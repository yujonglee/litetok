import type { ExactCountResult } from '@stopdividingbyfour/tokenizer-contract';
import type { APIRoute } from 'astro';
import { exactCounter } from '../../../lib/exact-count';
import { noStore } from '../../../lib/share-request';
import type { Share } from '../../../lib/shares';
import { shares } from '../../../lib/share-store';
import { socialImage } from '../../../lib/social-image';

const LIMITS = { startupWaitMs: 10_000, timeoutMs: 10_000 };

async function savedOrNewCount(share: Share): Promise<ExactCountResult> {
  if (share.exactTokens !== null) return { status: 'counted', tokens: share.exactTokens };
  const result = await exactCounter.count(share, LIMITS);
  if (result.status === 'counted') {
    // The count is still good for this image when it cannot be saved.
    await shares.setExactTokens(share.id, result.tokens).catch(console.error);
  }
  return result;
}

export const GET: APIRoute = async ({ params, cache, url }) => {
  const share = await shares.get(params.id!);
  if (!share) return new Response(null, { status: 404, headers: noStore });
  const result = await savedOrNewCount(share);
  const response = await socialImage(url, {
    ...share,
    exactTokens: result.status === 'counted' ? result.tokens : null,
  });
  if (result.status === 'starting' || result.status === 'failed') {
    // Do not keep the estimate-only card once the count is available again.
    cache.set(false);
    response.headers.set('Cache-Control', 'no-store');
  }
  return response;
};
