import assert from 'node:assert/strict';
import { test } from 'node:test';
import { firstSupported, type CounterBackend } from './counter.ts';
import { tokenServerCounter } from './token-server.ts';

const llama = { text: 'hello', model: 'meta-llama/Llama-3.1-8B', tokenizer: 'llama3' };

function server(response: () => Response) {
  const bodies: unknown[] = [];
  const counter = tokenServerCounter(
    {
      async fetch(_url, init) {
        bodies.push(JSON.parse(init.body as string));
        return response();
      },
    },
    () => true,
  );
  return { bodies, counter };
}

test('firstSupported picks the first match and resolves to null without one', async () => {
  const backend = (supported: boolean, tokens: number): CounterBackend => ({
    supports: () => supported,
    count: async () => tokens,
  });
  assert.equal(await firstSupported(backend(false, 1), backend(true, 2), backend(true, 3)).count(llama), 2);
  assert.equal(await firstSupported(backend(false, 1)).count(llama), null);
});

test('the token server is asked for an exact count by model, or by tokenizer for older shares', async () => {
  const { bodies, counter } = server(() => Response.json({ tokenizer: 'llama3', mode: 'exact', count: 7 }));
  assert.equal(await counter.count(llama), 7);
  assert.equal(await counter.count({ ...llama, model: null }), 7);
  assert.deepEqual(bodies, [
    { model: 'meta-llama/Llama-3.1-8B', mode: 'exact', text: 'hello' },
    { tokenizer: 'llama3', mode: 'exact', text: 'hello' },
  ]);
});

test('a missing tokenizer is null, while an outage or an estimate rejects', async () => {
  for (const status of [404, 422]) {
    assert.equal(await server(() => new Response(null, { status })).counter.count(llama), null);
  }
  await assert.rejects(server(() => new Response(null, { status: 503 })).counter.count(llama), /503/);
  await assert.rejects(server(() => Response.json({ mode: 'estimate', count: 7 })).counter.count(llama));
});
