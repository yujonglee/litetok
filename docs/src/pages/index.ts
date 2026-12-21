import type { APIRoute } from 'astro';
import { renderNotebook } from '../lib/notebook-template';

export const GET: APIRoute = (context) => {
  context.cache.set({ maxAge: 300 });
  return renderNotebook(context);
};
