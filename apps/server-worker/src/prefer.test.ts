import assert from 'node:assert/strict';
import { test } from 'node:test';
import { preferredWaitMs } from './prefer.ts';

test('reads the wait preference, capped at the maximum', () => {
  const wait = (prefer?: string) =>
    preferredWaitMs(new Headers(prefer === undefined ? {} : { Prefer: prefer }), 25_000);
  assert.equal(wait('wait=2'), 2000);
  assert.equal(wait('respond-async, wait=0'), 0);
  assert.equal(wait('wait=600'), 25_000);
  assert.equal(wait('wait=soon'), 25_000);
  assert.equal(wait(), 25_000);
});
