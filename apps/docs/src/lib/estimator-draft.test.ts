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
  DEFAULT_SAMPLE_TEXT,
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

test('validateShareText rejects empty and oversized text', () => {
  assert.equal(validateShareText('hello'), undefined);
  assert.equal(validateShareText('   '), 'Enter text to share.');
  assert.equal(validateShareText('a'.repeat(MAX_TEXT_BYTES + 1)), 'Keep shared text under 32 KiB.');
});
