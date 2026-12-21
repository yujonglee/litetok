import type { APIRoute } from 'astro';
import { renderNotebook } from '../../lib/notebook-template';
import { shares } from '../../lib/share-store';

export const GET: APIRoute = async (context) => {
  const share = await shares.get(context.params.id!);
  if (!share) return new Response('Snapshot not found', { status: 404, headers: { 'Cache-Control': 'no-store' } });

  return renderNotebook(context, share);
};
