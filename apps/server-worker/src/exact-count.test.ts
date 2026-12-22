import assert from 'node:assert/strict';
import { test } from 'node:test';
import { countExact } from './exact-count.ts';

const request = { model: 'meta-llama/Llama-3.1-8B', text: 'hello' };
const answer = (response: Response | undefined) => countExact({ fetch: async () => response }, request);

test('asks the server for an exact count', async () => {
  let body: unknown;
  const server = {
    async fetch(sent: Request) {
      body = await sent.json();
      return Response.json({ tokenizer: 'llama3', mode: 'exact', count: 7 });
    },
  };
  assert.deepEqual(await countExact(server, request), { status: 'counted', tokens: 7 });
  assert.deepEqual(body, { ...request, mode: 'exact' });
});

test('a missing tokenizer is unsupported', async () => {
  for (const status of [404, 422]) {
    assert.deepEqual(await answer(new Response(null, { status })), { status: 'unsupported' });
  }
});

test('an outage, a stopped server or an estimate is a failure', async (t) => {
  t.mock.method(console, 'error', () => {});
  for (const response of [
    new Response(null, { status: 503 }),
    undefined,
    Response.json({ mode: 'estimate', count: 7 }),
  ]) {
    assert.deepEqual(await answer(response), { status: 'failed' });
  }
  const unreachable = { fetch: () => Promise.reject(new Error('unreachable')) };
  assert.deepEqual(await countExact(unreachable, request), { status: 'failed' });
});
