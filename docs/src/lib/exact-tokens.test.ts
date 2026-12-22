import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readCorpusSamples } from '../../plugins/corpus-samples.mjs';
import { countExactTokens } from './exact-tokens.ts';

const { samples } = await readCorpusSamples();

test('exact counts match the labeled corpus', async () => {
  for (const { id, text, exact } of samples) {
    for (const tokenizer of ['cl100k_base', 'o200k_base']) {
      assert.equal(await countExactTokens({ text, model: null, tokenizer }), exact[tokenizer], `${id} ${tokenizer}`);
    }
  }
});

test('special token markers in shared text count as ordinary text', async () => {
  assert.ok((await countExactTokens({ text: '<|endoftext|>', model: 'gpt-5', tokenizer: 'o200k_base' }))! > 1);
});

test('only OpenAI models have an exact count', async () => {
  const count = (model: string, tokenizer: string) => countExactTokens({ text: 'hello', model, tokenizer });
  assert.equal(await count('openai/gpt-oss-20b', 'o200k_base'), 1);
  assert.equal(await count('ibm-granite/granite-4.0-h-small', 'cl100k_base'), undefined);
  assert.equal(await count('claude-sonnet-5-5', 'claude-4.7-5.x'), undefined);
});
