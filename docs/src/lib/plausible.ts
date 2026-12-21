import { readBoundedJson } from './shares.ts';

// Plausible uses these browser signals for bot filtering. Keep site credentials local.
const browserHeaders = new Set([
  'accept',
  'accept-language',
  'cache-control',
  'content-type',
  'origin',
  'pragma',
  'referer',
  'user-agent',
]);

export async function fetchPlausible(url: string, init?: RequestInit): Promise<Response> {
  // Never follow a redirect with the visitor's headers or serve scripts from another host.
  const response = await fetch(url, { ...init, redirect: 'manual' }).catch(() => null);
  if (!response || (response.status >= 300 && response.status < 400)) return new Response(null, { status: 502 });
  return response;
}

export async function forwardEvent(request: Request, site: URL, clientAddress: string): Promise<Response> {
  const origin = request.headers.get('Origin');
  if (origin && origin !== site.origin) return new Response(null, { status: 403 });

  const body = await readBoundedJson(request, 16 * 1024);
  if (body.status === 'too_large') return new Response(null, { status: 413 });
  if (body.status === 'invalid') return new Response(null, { status: 400 });

  const event = body.value;
  if (!event || typeof event !== 'object' || !('d' in event) || event.d !== site.hostname) {
    return new Response(null, { status: 400 });
  }
  if (!('n' in event) || typeof event.n !== 'string' || !event.n) {
    return new Response(null, { status: 400 });
  }

  const headers = new Headers();
  for (const [name, value] of request.headers) {
    if (browserHeaders.has(name) || name.startsWith('sec-ch-ua') || name.startsWith('sec-fetch-')) {
      headers.set(name, value);
    }
  }
  headers.set('CF-Connecting-IP', clientAddress);
  headers.set('X-Forwarded-For', clientAddress);

  const upstream = await fetchPlausible('https://plausible.io/api/event', {
    method: 'POST',
    headers,
    body: JSON.stringify(event),
  });

  const responseHeaders = new Headers({ 'Cache-Control': 'no-store', 'Content-Type': 'text/plain' });
  const dropped = upstream.headers.get('X-Plausible-Dropped');
  if (dropped) responseHeaders.set('X-Plausible-Dropped', dropped);
  return new Response(upstream.body, { status: upstream.status, headers: responseHeaders });
}
