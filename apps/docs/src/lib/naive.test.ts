import assert from 'node:assert/strict';
import { test } from 'node:test';
import { naiveTokens, tokenError } from './naive.ts';

test('len/4 rounds up to whole tokens', () => {
  assert.equal(naiveTokens(0), 0);
  assert.equal(naiveTokens(4), 1);
  assert.equal(naiveTokens(5), 2);
});

test('token errors show direction, ties and small differences without dividing by zero', () => {
  assert.equal(tokenError(0, 0), 'Matches the exact count');
  assert.equal(tokenError(1, 0), '1 token over');
  assert.equal(tokenError(20, 40), '20 tokens under (50%)');
  assert.equal(tokenError(50, 40), '10 tokens over (25%)');
  assert.equal(tokenError(7, 8), '1 token under (13%)');
  assert.equal(tokenError(300, 301), '1 token under (<1%)');
});
