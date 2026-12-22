import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readEstimatorCatalog } from '../../plugins/vite/estimator-models.ts';
import { DEFAULT_MODEL, groupModels, resolveModel } from './model-catalog.ts';

const { catalog } = await readEstimatorCatalog();

test('models resolve to the tokenizer family with a shipped estimator', () => {
  const expected = {
    [DEFAULT_MODEL]: 'o200k_base',
    'gpt-4o-mini': 'o200k_base',
    'gpt-4-turbo': 'cl100k_base',
    'ft:gpt-4o:acme': 'o200k_base',
    'ft:gpt-4:acme': 'cl100k_base',
    'meta-llama/Llama-3.1-8B-Instruct': 'llama3',
    'meta-llama/Llama-3.3-70B-Instruct': 'llama3',
    'claude-opus-5': 'claude-4.7-5.x',
  };
  for (const [model, tokenizer] of Object.entries(expected)) {
    assert.equal(resolveModel(catalog, model), tokenizer, model);
  }
  assert.deepEqual(catalog.estimators['claude-4.7-5.x'], { kind: 'single-user', model: 'claude-sonnet-5-5' });
});

test('models without a shipped estimator do not resolve', () => {
  assert.equal(resolveModel(catalog, 'gpt-5-labs/chat'), undefined);
  for (const model of ['', 'unknown', 'gpt-6', 'claude-sonnet-4-6', 'Qwen/Qwen3-8B', 'gpt-5 mini', 'constructor']) {
    assert.equal(resolveModel(catalog, model), undefined, model);
  }
});

test('groups list every model once', () => {
  const groups = groupModels(catalog);
  assert.deepEqual(
    groups.map((group) => group.label),
    ['OpenAI', 'Anthropic', 'Open models'],
  );
  assert.deepEqual(groups.flatMap((group) => group.models).toSorted(), Object.keys(catalog.models).toSorted());
});
