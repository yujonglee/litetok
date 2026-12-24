import assert from 'node:assert/strict';
import { test } from 'node:test';
import { count } from './count.ts';

const request = { model: 'meta-llama/Llama-3.1-8B', text: 'hello' };
const answer = (response: Response | undefined) => count({ fetch: async () => response }, request);

test('uses the public text shape and identifies the answer as an estimate', async () => {
  let body: unknown;
  const server = {
    async fetch(sent: Request) {
      assert.equal(new URL(sent.url).pathname, '/count');
      body = await sent.json();
      return Response.json({ text: 7 });
    },
  };
  assert.deepEqual(await count(server, request), { status: 'estimated', tokens: 7 });
  assert.deepEqual(body, request);
});

test('a missing tokenizer is unsupported', async () => {
  for (const status of [404, 422]) {
    assert.deepEqual(await answer(new Response(null, { status })), { status: 'unsupported' });
  }
});

test('Cohere passthrough counts token IDs and rejects malformed results', async () => {
  const cohere = { model: 'command-a-03-2025', text: 'Hello!', passthrough: 'cohere' as const };
  const server = {
    async fetch(sent: Request) {
      assert.equal(new URL(sent.url).pathname, '/v1/passthrough/tokenize');
      assert.deepEqual(await sent.json(), { model: cohere.model, text: cohere.text });
      return Response.json({ tokens: [28339, 8], token_strings: ['Hello', '!'] });
    },
  };
  assert.deepEqual(await count(server, cohere), { status: 'counted', tokens: 2 });
  const malformed = { fetch: async () => Response.json({ tokens: ['Hello'] }) };
  assert.deepEqual(await count(malformed, cohere), { status: 'failed' });
});

test('Grok passthrough sends the alias and counts tokens even across a split UTF-8 character', async () => {
  const grok = { model: 'grok-build-latest', text: '☕', passthrough: 'grok' as const };
  const server = {
    async fetch(sent: Request) {
      assert.equal(new URL(sent.url).pathname, '/v1/passthrough/tokenize-text');
      assert.deepEqual(await sent.json(), { model: grok.model, text: grok.text });
      return Response.json({
        token_ids: [
          { token_id: 10, token_bytes: [226, 152] },
          { token_id: 11, token_bytes: [149] },
        ],
      });
    },
  };
  assert.deepEqual(await count(server, grok), { status: 'counted', tokens: 2 });
});

function countGrok(response: Response) {
  const grok = { model: 'grok-4.7', text: 'hi', passthrough: 'grok' as const };
  return count({ fetch: async () => response }, grok);
}

test('Grok distinguishes a missing route from a provider rejection', async (t) => {
  t.mock.method(console, 'error', () => {});
  assert.deepEqual(await countGrok(new Response(null, { status: 404 })), { status: 'unsupported' });
  assert.deepEqual(await countGrok(new Response(null, { status: 422 })), { status: 'failed' });
  for (const status of [400, 404, 422, 429]) {
    const headers = { 'X-Token-Count-Engine': 'passthrough' };
    const response = Response.json({ error: 'text rejected' }, { status, headers });
    assert.deepEqual(await countGrok(response), { status: 'failed' });
    assert.equal(response.bodyUsed, true);
  }
});

test('the Grok count RPC cancels oversized streams before parsing', async () => {
  let cancelled = false;
  const chunk = new Uint8Array(1024 * 1024).fill(32);
  const body = new ReadableStream({
    start(controller) {
      for (let i = 0; i < 18; i++) controller.enqueue(chunk);
      controller.close();
    },
    cancel() {
      cancelled = true;
    },
  });
  assert.deepEqual(await countGrok(new Response(body)), { status: 'failed' });
  assert.equal(cancelled, true);
});

test('Grok replies must account for the entire input', async () => {
  for (const response of [
    Response.json({ token_ids: [42] }),
    Response.json({ token_ids: [{ token_id: 1, token_bytes: [104] }] }),
    Response.json({ token_ids: [{ token_id: 1, token_bytes: [104, 104] }] }),
  ]) {
    assert.deepEqual(await countGrok(response), { status: 'failed' });
  }
});

test('an outage, a stopped server or a malformed response is a failure', async (t) => {
  t.mock.method(console, 'error', () => {});
  for (const response of [new Response(null, { status: 503 }), undefined, Response.json({ text: [7] })]) {
    assert.deepEqual(await answer(response), { status: 'failed' });
  }
  const unreachable = { fetch: () => Promise.reject(new Error('unreachable')) };
  assert.deepEqual(await count(unreachable, request), { status: 'failed' });
});
