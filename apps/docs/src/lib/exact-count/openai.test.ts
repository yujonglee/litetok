import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readCorpusSamples } from '../../../plugins/vite/corpus-samples.ts';
import { readEstimatorCatalog } from '../../../plugins/vite/estimator-models.ts';
import { openAiCounter as createCounter } from './openai.ts';

const openAiCounter = createCounter((await readEstimatorCatalog()).catalog);
const { samples } = await readCorpusSamples();

const limits = { startupWaitMs: 0, timeoutMs: 1000 };

test('exact counts match the labeled corpus', async () => {
  for (const { id, text, exact } of samples) {
    for (const tokenizer of ['cl100k_base', 'o200k_base']) {
      const model = tokenizer === 'cl100k_base' ? 'gpt-4' : 'gpt-5';
      const result = await openAiCounter.count({ text, model, tokenizer }, limits);
      assert.deepEqual(result, { status: 'counted', tokens: exact[tokenizer] }, `${id} ${tokenizer}`);
    }
  }
});

test('special token markers in shared text count as ordinary text', async () => {
  const input = { text: '<|endoftext|>', model: 'gpt-5', tokenizer: 'o200k_base' };
  const result = await openAiCounter.count(input, limits);
  assert.ok(result.status === 'counted' && result.tokens > 1);
});

test('only OpenAI models are supported', () => {
  const supports = (model: string, tokenizer: string) => openAiCounter.supports({ text: 'hello', model, tokenizer });
  assert.equal(supports('openai/gpt-oss-20b', 'o200k_base'), false);
  assert.equal(supports('gpt-oss-custom', 'o200k_base'), false);
  assert.equal(supports('gpt-4o-mini', 'o200k_base'), true);
  assert.equal(supports('gpt-5', 'o200k_base'), true);
  assert.equal(supports('ibm-granite/granite-4.0-h-small', 'cl100k_base'), false);
  assert.equal(supports('claude-sonnet-5-5', 'claude-4.7-5.x'), false);
});
