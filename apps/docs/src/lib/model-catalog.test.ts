import assert from 'node:assert/strict';
import { test } from 'node:test';
import { estimateMessages, TextTokenizer } from 'stopdividingbyfour/wasm';
import { estimateWith } from './estimate-with.ts';
import { shareInputFrom } from './shares.ts';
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
    'ft:gpt-4.1:acme': 'o200k_base',
    'ft:gpt-4.1-mini-2025-04-14:acme': 'o200k_base',
    'ft:gpt-4.1-nano:acme': 'o200k_base',
    'pixtral-large-latest': 'mistral-sp-v7',
    'meta-llama/Llama-3.1-8B-Instruct': 'llama3',
    'meta-llama/Llama-3.3-70B-Instruct': 'llama3.3',
    'claude-opus-5': 'claude-4.7-5.x',
    'gemini-3.5-flash': 'gemma4-json',
    'grok-4.20': 'grok-4.20',
    'grok-4.3-latest': 'grok-4.20',
    'grok-build-latest': 'grok-4.7',
    'meta-models/Muse-Spark-Open-816B-A42B': 'muse-spark',
    'Qwen/Qwen3-8B': 'qwen3',
    'Qwen/Qwen3.5-9B': 'qwen3.5',
    'Qwen/Qwen4-35B-A3B': 'qwen4-compat',
  };
  for (const [model, tokenizer] of Object.entries(expected)) {
    assert.equal(resolveModel(catalog, model), tokenizer, model);
  }
  assert.deepEqual(
    { ...catalog.estimators['claude-4.7-5.x'] },
    { id: 'claude-4.7-5.x', kind: 'single-user', model: 'claude-sonnet-5-5' },
  );
});

test('models without a shipped estimator do not resolve', () => {
  assert.equal(resolveModel(catalog, 'gpt-5-labs/chat'), undefined);
  for (const model of ['', 'unknown', 'gpt-6', 'claude-sonnet-4-6', 'Qwen/Qwen-7B', 'gpt-5 mini', 'constructor']) {
    assert.equal(resolveModel(catalog, model), undefined, model);
  }
});

test('groups list every model once', () => {
  const groups = groupModels(catalog);
  assert.deepEqual(
    groups.map((group) => group.label),
    ['OpenAI', 'Anthropic', 'Google', 'xAI', 'Mistral', 'Open models'],
  );
  assert(groups.find((group) => group.label === 'Google')?.models.includes('gemini-3.5-flash'));
  assert(groups.find((group) => group.label === 'xAI')?.models.includes('grok-4.7'));
  assert(groups.find((group) => group.label === 'Mistral')?.models.includes('mistral-large-latest'));
  assert.deepEqual(groups.flatMap((group) => group.models).toSorted(), Object.keys(catalog.models).toSorted());
});

test('namespaced IDs take priority over provider prefixes and unknown providers fall back to Other', () => {
  const models = { 'gpt-labs/checkpoint': 'o200k_base', 'new-provider': 'o200k_base' };
  assert.deepEqual(groupModels({ ...catalog, models }), [
    { label: 'Open models', models: ['gpt-labs/checkpoint'] },
    { label: 'Other', models: ['new-provider'] },
  ]);
});

test('Grok aliases resolve to hosted text fits and public checkpoints use the tokenizer server', () => {
  for (const model of ['grok-4.3-latest', 'grok-build-latest', 'grok-4.7-latest']) {
    assert.equal(catalog.estimators[resolveModel(catalog, model)!]?.kind, 'hosted-text', model);
  }
  assert.equal(catalog.estimators['llama3.3']?.kind, 'text');
});

test('shares preserve the checkpoint tokenizer while reusing the measured estimator', () => {
  const model = 'meta-llama/Llama-3.3-70B-Instruct';
  const share = shareInputFrom({ model, text: 'hello' }, (name) => resolveModel(catalog, name));
  assert.equal(share?.tokenizer, 'llama3.3');
  assert.equal(catalog.estimators['llama3.3']?.id, 'llama3');
});

test('all model estimates use the selected WASM tokenizer or provider framing', () => {
  const text = 'Hello, world!';
  for (const [model, tokenizer] of Object.entries(catalog.models)) {
    const expected =
      catalog.estimators[tokenizer]?.kind === 'single-user'
        ? estimateMessages({ model, messages: [{ role: 'user', content: text }] }).total
        : TextTokenizer.fromModel(model).countEstimate(text);
    assert.equal(estimateWith(catalog, model, tokenizer, text), expected, model);
  }
});
