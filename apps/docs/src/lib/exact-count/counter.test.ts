import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { ExactCountRequest, TokenizerService } from '@stopdividingbyfour/tokenizer-contract';
import { firstSupported, type CounterBackend } from './counter.ts';
import { tokenServerCounter } from './token-server.ts';

const llama = { text: 'hello', model: 'meta-llama/Llama-3.1-8B', tokenizer: 'llama3' };
const limits = { startupWaitMs: 5, timeoutMs: 20 };

const counterFor = (countExact: TokenizerService['countExact']) => tokenServerCounter({ countExact }, () => true);

test('firstSupported picks the first match and is unsupported without one', async () => {
  const backend = (supported: boolean, tokens: number): CounterBackend => ({
    supports: () => supported,
    count: async () => ({ status: 'counted', tokens }),
  });
  const counter = firstSupported(backend(false, 1), backend(true, 2), backend(true, 3));
  assert.deepEqual(await counter.count(llama, limits), { status: 'counted', tokens: 2 });
  assert.deepEqual(await firstSupported(backend(false, 1)).count(llama, limits), { status: 'unsupported' });
});

test('the token server is asked by model, or by tokenizer for older shares', async () => {
  const requests: ExactCountRequest[] = [];
  const counter = counterFor(async (request, { startupWaitMs }) => {
    assert.equal(startupWaitMs, limits.startupWaitMs);
    requests.push(request);
    return { status: 'starting' };
  });
  assert.deepEqual(await counter.count(llama, limits), { status: 'starting' });
  await counter.count({ ...llama, model: null }, limits);
  assert.deepEqual(requests, [
    { model: 'meta-llama/Llama-3.1-8B', text: 'hello' },
    { tokenizer: 'llama3', text: 'hello' },
  ]);
});

test('an unreachable or slow token server is a failure', async (t) => {
  t.mock.method(console, 'error', () => {});
  const failed = { status: 'failed' };
  assert.deepEqual(await counterFor(() => Promise.reject(new Error('unreachable'))).count(llama, limits), failed);
  assert.deepEqual(await counterFor(() => new Promise(() => {})).count(llama, limits), failed);
});
