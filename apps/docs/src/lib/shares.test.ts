import assert from 'node:assert/strict';
import { test } from 'node:test';
import { DEFAULT_MODEL } from './model-catalog.ts';
import { shareHash } from './share-hash.ts';
import { MAX_TEXT_BYTES, readBoundedJson, shareInputFrom } from './shares.ts';

test('share identity includes the exact text and settings and excludes the computed count', () => {
  const draft = { text: 'Hello, 世界!', model: DEFAULT_MODEL, tokenizer: 'o200k_base', locale: 'en' };
  const hash = shareHash(draft);
  const counted = { ...draft, exactTokens: 5 };
  assert.equal(shareHash(counted), hash);
  assert.notEqual(shareHash({ ...draft, text: draft.text + ' ' }), hash);
  assert.notEqual(shareHash({ ...draft, model: 'gpt-4o' }), hash);
  assert.notEqual(shareHash({ ...draft, tokenizer: 'cl100k_base' }), hash);
  assert.notEqual(shareHash({ ...draft, locale: 'ko' }), hash);
});

test('readBoundedJson accepts valid JSON without Content-Length', async () => {
  const req = new Request('https://example.com/api/shares', {
    method: 'POST',
    body: JSON.stringify({ edits: {}, locale: 'en' }),
  });
  assert.deepEqual(await readBoundedJson(req, 1024), {
    status: 'ok',
    value: { edits: {}, locale: 'en' },
  });
});

test('readBoundedJson rejects payloads exceeding maxBytes without Content-Length', async () => {
  const stream = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(new Uint8Array(60).fill(97));
      controller.enqueue(new Uint8Array(60).fill(97));
      controller.close();
    },
  });
  const req = new Request('https://example.com/api/shares', {
    method: 'POST',
    body: stream,
    duplex: 'half',
  } as RequestInit);
  assert.deepEqual(await readBoundedJson(req, 100), { status: 'too_large' });
});

test('readBoundedJson rejects spoofed Content-Length when streamed body exceeds maxBytes', async () => {
  const req = new Request('https://example.com/api/shares', {
    method: 'POST',
    headers: { 'Content-Length': '10' },
    body: 'a'.repeat(200),
  });
  assert.deepEqual(await readBoundedJson(req, 100), { status: 'too_large' });
});

test('readBoundedJson fast-rejects Content-Length above maxBytes', async () => {
  const req = new Request('https://example.com/api/shares', {
    method: 'POST',
    headers: { 'Content-Length': '999999' },
    body: '{}',
  });
  assert.deepEqual(await readBoundedJson(req, 100), { status: 'too_large' });
});

test('readBoundedJson returns invalid for malformed JSON', async () => {
  const req = new Request('https://example.com/api/shares', {
    method: 'POST',
    body: '{not-json',
  });
  assert.deepEqual(await readBoundedJson(req, 1024), { status: 'invalid' });
});

const tokenizerForModel = (model: string) => (model === DEFAULT_MODEL ? 'o200k_base' : undefined);

test('shareInputFrom accepts valid text share with defaults', () => {
  assert.deepEqual(shareInputFrom({ text: 'Hello, world!', model: DEFAULT_MODEL }, tokenizerForModel), {
    text: 'Hello, world!',
    model: DEFAULT_MODEL,
    tokenizer: 'o200k_base',
    locale: 'en',
  });
});

test('shareInputFrom rejects blank text, unknown models, and oversized payloads', () => {
  assert.equal(shareInputFrom({ text: '   ', model: DEFAULT_MODEL }, tokenizerForModel), null);
  assert.equal(shareInputFrom({ text: 'hello' }, tokenizerForModel), null);
  assert.equal(shareInputFrom({ text: 'hello', model: 'unknown' }, tokenizerForModel), null);
  assert.equal(shareInputFrom({ text: 'a'.repeat(MAX_TEXT_BYTES + 1), model: DEFAULT_MODEL }, tokenizerForModel), null);
});
