import type { APIRoute } from 'astro';
import { notebookUrl, shareId } from '../../lib/share-links';
import { noStore } from '../../lib/share-request';

// Preserve links copied before the notebook accepted shared state.
export const GET: APIRoute = ({ params, redirect, url }) => {
  const id = shareId.safeParse(params.id);
  if (!id.success) return new Response('Share not found', { status: 404, headers: noStore });
  return redirect(notebookUrl(new URL(import.meta.env.BASE_URL, url), id.data).href, 301);
};
