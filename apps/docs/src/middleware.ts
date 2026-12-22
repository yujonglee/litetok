import { defineMiddleware } from 'astro:middleware';

export const onRequest = defineMiddleware(async (context, next) => {
  const response = await next();

  // Never edge-cache error responses even if a declarative routeRule matches the path.
  if (response.status >= 400) {
    context.cache.set(false);
  }

  // Prevent browsers from caching HTML across Worker deploys (hashed /_astro/* chunks change per build).
  // Edge caching is configured declaratively via routeRules + Cloudflare Workers Cache.
  const contentType = response.headers.get('content-type') ?? '';
  if (contentType.includes('text/html') && !response.headers.has('cache-control')) {
    const headers = new Headers(response.headers);
    headers.set('Cache-Control', 'no-store');
    return new Response(response.body, {
      status: response.status,
      statusText: response.statusText,
      headers,
    });
  }

  return response;
});
