import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fetchPlausible, forwardEvent } from './plausible.ts';

const site = new URL('https://example.com/a/event');
const ip = '192.0.2.1';
const pageview = JSON.stringify({ n: 'pageview', d: site.hostname, u: site.origin });

test('forwards browser signals and the verified IP without site credentials', async (t) => {
  const upstream = t.mock.method(
    globalThis,
    'fetch',
    async () => new Response('ok', { status: 202, headers: { 'Set-Cookie': 'test=1', 'X-Plausible-Dropped': '1' } }),
  );
  const request = new Request(site, {
    method: 'POST',
    body: pageview,
    headers: {
      Origin: site.origin,
      'User-Agent': 'visitor',
      'Sec-CH-UA-Mobile': '?0',
      'Sec-Fetch-Site': 'same-origin',
      'X-Forwarded-For': 'spoofed',
      Cookie: 'test=1',
      Authorization: 'test',
    },
  });

  const response = await forwardEvent(request, site, ip);
  const call = upstream.mock.calls[0];
  assert.ok(call);
  const [url, init] = call.arguments;
  assert.equal(url, 'https://plausible.io/api/event');
  assert.ok(init?.headers instanceof Headers);
  assert.equal(init.method, 'POST');
  assert.equal(init.body, pageview);
  assert.equal(init.headers.get('User-Agent'), 'visitor');
  assert.equal(init.headers.get('Sec-CH-UA-Mobile'), '?0');
  assert.equal(init.headers.get('Sec-Fetch-Site'), 'same-origin');
  assert.equal(init.headers.get('CF-Connecting-IP'), ip);
  assert.equal(init.headers.get('X-Forwarded-For'), ip);
  assert.equal(init.headers.has('Cookie'), false);
  assert.equal(init.headers.has('Authorization'), false);
  assert.equal(response.status, 202);
  assert.equal(await response.text(), 'ok');
  assert.equal(response.headers.get('X-Plausible-Dropped'), '1');
  assert.equal(response.headers.has('Set-Cookie'), false);
});

test('rejects foreign, invalid and oversized events before contacting Plausible', async (t) => {
  const upstream = t.mock.method(globalThis, 'fetch', async () => new Response());
  for (const [body, origin, status] of [
    [pageview, 'https://other.example', 403],
    ['{"d":"other.example","n":"pageview"}', site.origin, 400],
    ['{"d":"example.com"}', site.origin, 400],
    ['invalid', site.origin, 400],
    ['x'.repeat(16385), site.origin, 413],
  ] as const) {
    const request = new Request(site, { method: 'POST', body, headers: { origin } });
    assert.equal((await forwardEvent(request, site, ip)).status, status);
  }
  assert.equal(upstream.mock.callCount(), 0);
});

test('blocks upstream redirects', async (t) => {
  t.mock.method(globalThis, 'fetch', async () => Response.redirect('https://other.example'));
  assert.equal((await fetchPlausible('https://plausible.io/js/pa-test.js')).status, 502);
});
