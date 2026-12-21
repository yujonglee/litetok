import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';
import {
  computeNaiveErrorPercent,
  DEFAULT_SAMPLE_TEXT,
  formatNaiveDelta,
  getEstimatorDraft,
  resetEstimatorDraft,
  setEstimatorText,
  setEstimatorTokenizer,
  setShareDialogOpen,
  subscribeEstimatorDraft,
  validateShareText,
} from './estimator-draft.ts';
import { DEFAULT_TOKENIZER, MAX_TEXT_BYTES } from './shares.ts';

beforeEach(() => {
  resetEstimatorDraft();
});

test('estimator draft initializes with sample text and default tokenizer', () => {
  assert.deepEqual(getEstimatorDraft(), {
    text: DEFAULT_SAMPLE_TEXT,
    tokenizer: DEFAULT_TOKENIZER,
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

  setEstimatorTokenizer('cl100k_base');
  assert.equal(notifications, 2);
  assert.equal(getEstimatorDraft().tokenizer, 'cl100k_base');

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
