import assert from 'node:assert/strict';
import { test } from 'node:test';
import { computeNaiveErrorPercent, formatNaiveDelta, naiveTokens } from './naive.ts';

test('len/4 rounds up to whole tokens', () => {
  assert.equal(naiveTokens(0), 0);
  assert.equal(naiveTokens(4), 1);
  assert.equal(naiveTokens(5), 2);
});

test('len/4 compares with the exact count when available and falls back to the estimate', () => {
  assert.equal(computeNaiveErrorPercent(110, 100, 125), -20);
  assert.equal(formatNaiveDelta(computeNaiveErrorPercent(110, 100, null)), 'len/4 is 9% under');
  assert.equal(computeNaiveErrorPercent(110, 100, 0), 0);
});

test('computeNaiveErrorPercent and formatNaiveDelta describe len/4 drift', () => {
  assert.equal(computeNaiveErrorPercent(0, 0), 0);
  assert.equal(computeNaiveErrorPercent(40, 20), -50);
  assert.equal(computeNaiveErrorPercent(40, 50), 25);

  assert.equal(formatNaiveDelta(0), 'Matches len/4');
  assert.equal(formatNaiveDelta(-50), 'len/4 is 50% under');
  assert.equal(formatNaiveDelta(25), 'len/4 is +25% over');
  assert.equal(formatNaiveDelta(computeNaiveErrorPercent(9, 7, 8)), 'len/4 is 13% under');
  assert.equal(formatNaiveDelta(computeNaiveErrorPercent(300, 300, 301)), 'len/4 is <1% under');
});
