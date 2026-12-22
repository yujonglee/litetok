import type { APIRoute } from 'astro';
import { proxyScriptUrl } from '../../lib/env';
import { forwardEvent } from '../../lib/plausible';

export const POST: APIRoute = (context) => {
  if (!proxyScriptUrl || context.url.origin !== __NOTEBOOK_PROJECT__.site) return new Response(null, { status: 404 });
  return forwardEvent(context.request, context.url, context.clientAddress);
};
