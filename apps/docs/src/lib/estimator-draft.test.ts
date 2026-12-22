import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { beforeEach, test } from 'node:test';
import { readCorpusSamples } from '../../plugins/vite/corpus-samples.ts';
import { DEFAULT_MODEL } from './model-catalog.ts';
import { MAX_TEXT_BYTES } from './shares.ts';

const { samples } = await readCorpusSamples();
registerHooks({
  load: (url, context, next) =>
    url.endsWith('?samples')
      ? { format: 'module', source: 'export default ' + JSON.stringify(samples), shortCircuit: true }
      : next(url, context),
});

const {
  computeNaiveErrorPercent,
  DEFAULT_SAMPLE_TEXT,
  formatNaiveDelta,
  getEstimatorDraft,
  resetEstimatorDraft,
  setEstimatorModel,
  setEstimatorText,
  setShareDialogOpen,
  subscribeEstimatorDraft,
  validateShareText,
} = await import('./estimator-draft.ts');

beforeEach(() => {
  resetEstimatorDraft();
});

test('estimator draft initializes with sample text and default model', () => {
  assert.deepEqual(getEstimatorDraft(), {
    text: DEFAULT_SAMPLE_TEXT,
    model: DEFAULT_MODEL,
    touched: false,
    shareDialogOpen: false,
  });
});

test('updating text marks draft touched and notifies subscribers', () => {
  let notifications = 0;
  const unsubscribe = subscribeEstimatorDraft(() => {
    notifications += 1;
  });

  setEstimatorText('こんにちは');
  assert.equal(notifications, 1);
  assert.equal(getEstimatorDraft().text, 'こんにちは');
  assert.equal(getEstimatorDraft().touched, true);

  // No-op update does not notify
  setEstimatorText('こんにちは');
  assert.equal(notifications, 1);

  setEstimatorModel('gpt-4');
  assert.equal(notifications, 2);
  assert.equal(getEstimatorDraft().model, 'gpt-4');

  setShareDialogOpen(true);
  assert.equal(notifications, 3);
  assert.equal(getEstimatorDraft().shareDialogOpen, true);

  unsubscribe();
  setShareDialogOpen(false);
  assert.equal(notifications, 3);
});

test('computeNaiveErrorPercent and formatNaiveDelta describe len/4 drift', () => {
  assert.equal(computeNaiveErrorPercent(0, 0), 0);
  assert.equal(computeNaiveErrorPercent(40, 20), -50);
  assert.equal(computeNaiveErrorPercent(40, 50), 25);

  assert.equal(formatNaiveDelta(0), 'Matches len/4');
  assert.equal(formatNaiveDelta(-50), 'len/4 is 50% under');
  assert.equal(formatNaiveDelta(25), 'len/4 is +25% over');
});

test('validateShareText rejects empty and oversized text', () => {
  assert.equal(validateShareText('hello'), undefined);
  assert.equal(validateShareText('   '), 'Enter text to share.');
  assert.equal(validateShareText('a'.repeat(MAX_TEXT_BYTES + 1)), 'Keep shared text under 32 KiB.');
});
