import assert from 'node:assert/strict';
import { test } from 'node:test';
import { homePage, sharePage } from './notebook-pages.ts';

const base = new URL('https://example.com/');

test('index the homepage, but not a draft opened from the URL', () => {
  const page = { url: 'https://example.com/', image: 'https://example.com/og.png' };
  assert.deepEqual(homePage(base, { hasDraft: false }), { ...page, indexed: true });
  assert.deepEqual(homePage(base, { hasDraft: true }), { ...page, indexed: false });
});

test('describe a share and open its draft', () => {
  const id = '3f0c1f5e-8a55-4a83-9d3c-0d5f6f1f2a10';
  const share = {
    id,
    text: 'Hello',
    model: 'gpt-4o',
    tokenizer: 'o200k_base',
    locale: 'en',
    exactTokens: 1200,
    createdAt: '2026-01-01T00:00:00Z',
  };
  assert.deepEqual(sharePage(base, share, { chars: 5000, tokens: 1234, naive: 1250 }, '<p>estimator</p>'), {
    title: '~1,234 tokens (gpt-4o) · stopdividingbyfour',
    description: 'Estimated 1,234 tokens with gpt-4o for 5,000 chars (len/4 guesses 1,250).',
    url: `https://example.com/?state=${id}`,
    image: `https://example.com/s/${id}/og.png`,
    draft: { text: 'Hello', model: 'gpt-4o', exactTokens: 1200 },
    html: { '[data-slot="estimator"]': '<p>estimator</p>' },
  });
});
