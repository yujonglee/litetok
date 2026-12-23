import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import { readCorpusSamples } from '../../plugins/vite/corpus-samples.ts';
import { readEstimatorCatalog } from '../../plugins/vite/estimator-models.ts';
import { tokenError } from './naive.ts';

const { samples } = await readCorpusSamples();
const { catalog } = await readEstimatorCatalog();
registerHooks({
  load(url, context, next) {
    if (!url.endsWith('?estimators')) return next(url, context);
    return { format: 'module', source: 'export default ' + JSON.stringify(catalog), shortCircuit: true };
  },
});
const { computeLiveEstimate } = await import('./model-estimates.ts');
const json = samples.find((sample) => sample.id === 'json')!;

test('the JSON sample uses tokenizer counts only for eligible models', () => {
  const proxy = computeLiveEstimate({ text: json.text, model: 'gpt-6.1-terra' }, json);
  assert.equal(proxy.tokens, 96);
  assert.equal(proxy.exact, undefined);
  assert.equal(proxy.naive, 67);

  const supported = computeLiveEstimate({ text: json.text, model: 'gpt-5' }, json);
  assert.equal(supported.tokens, 96);
  assert.equal(supported.exact, 95);
  assert.equal(tokenError(supported.naive, supported.exact), '28 tokens under (29%)');
  assert.equal(tokenError(supported.tokens, supported.exact), '1 token over (1%)');
});

test('saved model counts take precedence over sample eligibility and tokenizer totals', () => {
  for (const model of ['gpt-6.1-terra', 'gpt-5']) {
    const saved = computeLiveEstimate({ text: json.text, model, exactTokens: 100 }, json);
    assert.equal(saved.exact, 100);
    assert.equal(tokenError(saved.naive, saved.exact), '33 tokens under (33%)');
  }
});

for (const [model, framed, spaces, newlines] of [
  ['gpt-5', false, 1, 132],
  ['claude-sonnet-5-5', true, 9, 210],
] as const) {
  test(`live counts preserve spaces and newlines but skip empty text for ${model}`, () => {
    for (const [text, tokens] of [
      [' '.repeat(200), spaces],
      ['\n'.repeat(200), newlines],
      ['', 0],
    ] as const) {
      const estimate = computeLiveEstimate({ text, model });
      assert.equal(estimate.framed, framed);
      assert.equal(estimate.nonEmpty, text.length > 0);
      assert.equal(estimate.tokens, tokens);
      assert.equal(estimate.chars, text.length);
      assert.equal(estimate.bytes, text.length);
    }
  });
}
