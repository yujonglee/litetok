import assert from 'node:assert/strict';
import { test } from 'node:test';
import { countNotice } from './count-notice.ts';

const idle = { error: null, isFetching: false };
const failure = new Error('Too many requests.');

test('each count state has its own notice', () => {
  const notice = (query: Partial<Parameters<typeof countNotice>[0]>) =>
    countNotice({ ...idle, ...query }, 'some-model');
  assert.deepEqual(notice({ isFetching: true }), { text: 'Counting tokens…', busy: true });
  assert.deepEqual(notice({ data: { status: 'starting' } }), { text: 'Starting the tokenizer server…', busy: true });
  assert.deepEqual(notice({ data: { status: 'estimated', tokens: 1234 } }), { text: 'Estimate: 1,234 tokens' });
  assert.deepEqual(notice({ data: { status: 'counted', tokens: 1234 } }), { text: 'Exact count: 1,234 tokens' });
  assert.deepEqual(notice({ data: { status: 'counted', tokens: 1 } }), { text: 'Exact count: 1 token' });
  assert.match(notice({ data: { status: 'unsupported' } }).text, /^some-model has no public tokenizer/);
});

test('a failure offers a retry, and retrying shows progress again', () => {
  const data = { status: 'starting' } as const;
  assert.deepEqual(countNotice({ data, error: failure, isFetching: false }, 'm'), {
    text: failure.message,
    retry: true,
  });
  assert.equal(countNotice({ data, error: failure, isFetching: true }, 'm').busy, true);
});
