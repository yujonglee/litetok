import type { CountResult } from '@stopdividingbyfour/tokenizer-contract';
import type { APIRoute } from 'astro';
import { shareCounter } from '../../../lib/exact-count';
import { hostedProvider, isHostedTokenizer } from '../../../lib/model-estimates';
import { noStore } from '../../../lib/share-request';
import type { Share } from '../../../lib/shares';
import { shares } from '../../../lib/share-store';
import { socialImage } from '../../../lib/social-image';

const LIMITS = { startupWaitMs: 10_000, timeoutMs: 10_000 };

async function savedOrNewCount(share: Share): Promise<CountResult | null> {
  if (share.exactTokens !== null) return { status: 'counted', tokens: share.exactTokens };
  // Older shares predate the xAI disclosure. A reader cannot authorize sending the author's text.
  if (hostedProvider(share.model) || isHostedTokenizer(share.tokenizer)) return null;
  const result = await shareCounter.count(share, LIMITS);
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
    estimatedTokens: result?.status === 'estimated' ? result.tokens : undefined,
    exactTokens: result?.status === 'counted' ? result.tokens : null,
  });
  if (!result || result.status === 'starting' || result.status === 'failed') {
    // Do not keep the estimate-only card once the count is available again.
    cache.set(false);
    response.headers.set('Cache-Control', 'no-store');
  }
  return response;
};
