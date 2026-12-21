import type { APIRoute } from 'astro';
import { proxyScriptUrl } from '../../lib/env';
import { fetchPlausible } from '../../lib/plausible';

export const GET: APIRoute = async ({ cache, url }) => {
  if (!proxyScriptUrl || url.origin !== __NOTEBOOK_PROJECT__.site) return new Response(null, { status: 404 });

  const upstream = await fetchPlausible(proxyScriptUrl);
  if (!upstream.ok) return new Response(null, { status: upstream.status });

  cache.set({ maxAge: 300 });
  return new Response(upstream.body, {
    headers: { 'Content-Type': 'text/javascript; charset=utf-8' },
  });
};
