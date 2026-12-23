import type { APIRoute } from 'astro';
import { z } from 'zod';
import { renderNotebook } from '../lib/notebook-template';
import { shareId } from '../lib/share-links';
import { shares } from '../lib/share-store';

const sharedState = z.tuple([shareId]);

export const GET: APIRoute = async (context) => {
  if (context.url.searchParams.has('text')) context.cache.set(false);
  const values = context.url.searchParams.getAll('state');
  if (!values.length) return renderNotebook(context);

  const state = sharedState.safeParse(values);
  const share = state.success ? await shares.get(state.data[0]) : null;
  return renderNotebook(context, share);
};
