import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { ExactCountRequest, TokenizerService } from '@stopdividingbyfour/tokenizer-contract';
import { readEstimatorCatalog } from '../../../plugins/vite/estimator-models.ts';
import { firstSupported, type CounterBackend } from './counter.ts';
import { openAiCounter } from './openai.ts';
import { tokenServerCounter } from './token-server.ts';

const llama = { text: 'hello', model: 'meta-llama/Llama-3.1-8B', tokenizer: 'llama3' };
const limits = { startupWaitMs: 5, timeoutMs: 20 };

const { catalog } = await readEstimatorCatalog();
const counterFor = (countExact: TokenizerService['countExact']) => tokenServerCounter({ countExact }, catalog);

test('only registered Grok models opt into xAI passthrough and preserve the requested alias', async () => {
  const requests: ExactCountRequest[] = [];
  const counter = firstSupported(
    counterFor(async (request) => {
      requests.push(request);
      return { status: 'counted', tokens: 1 };
    }),
  );
  for (const model of ['grok-4.3-latest', 'grok-build-latest', 'grok-4.7-latest']) {
    const input = { text: 'hi', model, tokenizer: catalog.models[model]! };
    assert.deepEqual(await counter.count(input, limits), { status: 'counted', tokens: 1 });
    assert.deepEqual(requests.pop(), { text: 'hi', model, passthrough: 'grok' });
  }
  for (const model of ['grok-unknown', 'claude-sonnet-5-5']) {
    const input = { text: 'hi', model, tokenizer: catalog.models[model] ?? 'grok-4.7' };
    assert.deepEqual(await counter.count(input, limits), { status: 'unsupported' });
  }
  assert.deepEqual(await counter.count({ ...llama, model: 'grok-4.7' }, limits), { status: 'unsupported' });
  assert.deepEqual(requests, []);
});

test('firstSupported picks the first match and is unsupported without one', async () => {
  const backend = (supported: boolean, tokens: number): CounterBackend => ({
    supports: () => supported,
    count: async () => ({ status: 'counted', tokens }),
  });
  const counter = firstSupported(backend(false, 1), backend(true, 2), backend(true, 3));
  assert.deepEqual(await counter.count(llama, limits), { status: 'counted', tokens: 2 });
  assert.deepEqual(await firstSupported(backend(false, 1)).count(llama, limits), { status: 'unsupported' });
});

test('count matches without exact sources skip RPC while checkpoints still use the server', async () => {
  const requests: ExactCountRequest[] = [];
  const server = counterFor(async (request, { startupWaitMs }) => {
    assert.equal(startupWaitMs, limits.startupWaitMs);
    requests.push(request);
    return { status: 'starting' };
  });
  const counter = firstSupported(openAiCounter(catalog), server);
  const model = 'gpt-6-astra';
  assert.equal(catalog.models[model], 'o200k_base');
  const input = { text: 'hello', model, tokenizer: catalog.models[model] };
  assert.deepEqual(await counter.count(input, limits), { status: 'unsupported' });
  assert.deepEqual(requests, []);
  assert.deepEqual(await counter.count(llama, limits), { status: 'starting' });
  assert.deepEqual(requests, [{ model: 'meta-llama/Llama-3.1-8B', text: 'hello' }]);
});

test('an unreachable or slow token server is a failure', async (t) => {
  t.mock.method(console, 'error', () => {});
  const failed = { status: 'failed' };
  assert.deepEqual(await counterFor(() => Promise.reject(new Error('unreachable'))).count(llama, limits), failed);
  assert.deepEqual(await counterFor(() => new Promise(() => {})).count(llama, limits), failed);
});
