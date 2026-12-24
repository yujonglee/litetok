import assert from 'node:assert/strict';
import { test } from 'node:test';
import { estimateMessages, requestModels, TextTokenizer } from 'stopdividingbyfour/wasm';
import { estimateWith } from './estimate-with.ts';
import { shareInputFrom } from './shares.ts';
import { readEstimatorCatalog } from '../../plugins/vite/estimator-models.ts';
import { DEFAULT_MODEL, groupModels, hostedProvider, resolveModel } from './model-catalog.ts';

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
});

test('the bundled picker keeps fit metadata without snapshot weights', () => {
  assert.deepEqual(catalog.estimators['mistral-sp-v7'], { id: 'mistral-sp-v1', kind: 'text' });
  assert.deepEqual(catalog.estimators['grok-4.20'], { id: 'grok-4.20', kind: 'hosted-text' });
  assert.deepEqual(catalog.estimators['claude-4.7-5.x'], {
    id: 'claude-4.7-5.x',
    kind: 'single-user',
    model: 'claude-sonnet-5-5',
  });
  assert.doesNotMatch(JSON.stringify(catalog), /"(fits|bits|coefficients_sha256|training)":/);
});

test('text models, prefixes and namespace boundaries match the WASM package', () => {
  const requests = new Set(requestModels());
  const probes = Object.keys(catalog.models);
  for (const prefix of Object.keys(catalog.prefixes)) {
    probes.push(prefix + 'x');
    if (!prefix.includes('/')) probes.push(prefix + '-labs/chat');
  }
  for (const model of probes) {
    let tokenizer: string | undefined;
    try {
      tokenizer = TextTokenizer.fromModel(model).name;
    } catch {
      // Unknown models and request-only estimators have no raw text tokenizer.
    }
    const resolved = resolveModel(catalog, model);
    if (requests.has(model)) {
      assert.equal(tokenizer, undefined, model);
      assert.equal(catalog.estimators[resolved!]?.kind, 'single-user', model);
    } else {
      const expected = tokenizer && Object.hasOwn(catalog.estimators, tokenizer) ? tokenizer : undefined;
      assert.equal(resolved, expected, model);
    }
  }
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
    ['OpenAI', 'Anthropic', 'Google', 'xAI', 'Mistral', 'Cohere', 'Open models'],
  );
  assert(groups.find((group) => group.label === 'Google')?.models.includes('gemini-3.5-flash'));
  assert(groups.find((group) => group.label === 'xAI')?.models.includes('grok-4.7'));
  assert(groups.find((group) => group.label === 'Mistral')?.models.includes('mistral-large-latest'));
  const cohere = groups.find((group) => group.label === 'Cohere')!.models;
  assert.equal(cohere.length, 36);
  assert(cohere.every((model) => catalog.models[model]!.startsWith('cohere-')));
  assert.deepEqual(groups.flatMap((group) => group.models).toSorted(), Object.keys(catalog.models).toSorted());
});

test('legacy OpenAI IDs join the OpenAI group without claiming similar names', () => {
  const legacy = [
    'ada',
    'babbage',
    'code-cushman-001',
    'code-davinci-002',
    'code-davinci-edit-001',
    'code-search-ada-code-001',
    'curie',
    'cushman-codex',
    'davinci',
    'davinci-codex',
    'gpt2',
    'text-ada-001',
    'text-babbage-001',
    'text-curie-001',
    'text-davinci-003',
    'text-search-curie-doc-001',
    'text-similarity-davinci-001',
  ];
  const others = ['adapter', 'code-llama', 'curie-next', 'gpt2-clone', 'text-bison'];
  const models = Object.fromEntries([...legacy, ...others].map((model) => [model, 'o200k_base']));
  assert.deepEqual(groupModels({ ...catalog, models }), [
    { label: 'OpenAI', models: legacy },
    { label: 'Other', models: others },
  ]);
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

test('only registered hosted-text Grok models have a passthrough provider', () => {
  for (const [model, tokenizer] of Object.entries(catalog.models)) {
    const hostedGrok = model.startsWith('grok-') && catalog.estimators[tokenizer]?.kind === 'hosted-text';
    assert.equal(hostedProvider(catalog, model), hostedGrok ? 'grok' : undefined, model);
  }
  const models = { 'grok-local': 'llama3', 'other-host': 'grok-4.7' };
  const prefixes = { 'grok-': 'grok-4.7' };
  for (const model of ['grok-local', 'other-host', 'grok-unknown']) {
    assert.equal(hostedProvider({ ...catalog, models, prefixes }, model), undefined, model);
  }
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
