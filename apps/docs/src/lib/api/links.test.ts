import assert from 'node:assert/strict';
import { test } from 'node:test';
import { brokenLinks } from './links.ts';

test('only links to missing pages and headings are broken', () => {
  const pages = new Map([
    [
      '/api',
      '<h1 id="top">API</h1><a href="/api/python#count">a</a><a href="/s/1">b</a><a href="https://x.dev/api/y">c</a>',
    ],
    [
      '/api/python',
      '<h2 class="x" id="count"></h2><a href="/api">a</a><a href="#nope">b</a><a class="y" href="/api/go">c</a>',
    ],
  ]);
  assert.deepEqual(brokenLinks(pages, ['/api']), ['/api/python links to #nope', '/api/python links to /api/go']);
});
