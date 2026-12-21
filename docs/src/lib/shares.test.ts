import assert from 'node:assert/strict';
import { test } from 'node:test';
import { DEFAULT_TOKENIZER, MAX_TEXT_BYTES, readBoundedJson, shareInputFrom } from './shares.ts';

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

test('shareInputFrom accepts valid text share with defaults', () => {
  assert.deepEqual(shareInputFrom({ text: 'Hello, world!' }, ['o200k_base', 'cl100k_base']), {
    text: 'Hello, world!',
    tokenizer: DEFAULT_TOKENIZER,
    locale: 'en',
  });
});

test('shareInputFrom rejects blank text, unknown tokenizers, and oversized payloads', () => {
  const supported = ['o200k_base'];
  assert.equal(shareInputFrom({ text: '   ' }, supported), null);
  assert.equal(shareInputFrom({ text: 'hello', tokenizer: 'unknown' }, supported), null);
  assert.equal(shareInputFrom({ text: 'a'.repeat(MAX_TEXT_BYTES + 1) }, supported), null);
});
