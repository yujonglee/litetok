import type { APIRoute } from 'astro';
import { shares } from '../../../lib/share-store';
import { socialImage } from '../../../lib/social-image';

export const GET: APIRoute = async ({ params, cache }) => {
  const share = await shares.get(params.id!);
  if (!share) return new Response(null, { status: 404, headers: { 'Cache-Control': 'no-store' } });
  cache.set({ maxAge: 86400 });
  return socialImage(share);
};
