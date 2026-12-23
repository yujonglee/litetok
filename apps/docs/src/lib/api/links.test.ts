import assert from 'node:assert/strict';
import { test } from 'node:test';
import { brokenLinks } from './links.ts';

test('only links to missing pages and headings are broken', () => {
  const pages = new Map([
    [
      '/docs',
      '<h1 id="top">API</h1><a href="/docs/python#count">a</a><a href="/s/1">b</a><a href="https://x.dev/docs/y">c</a>',
    ],
    [
      '/docs/python',
      '<h2 class="x" id="count"></h2><a href="/docs">a</a><a href="#nope">b</a><a class="y" href="/docs/go">c</a>',
    ],
  ]);
  assert.deepEqual(brokenLinks(pages, ['/docs']), ['/docs/python links to #nope', '/docs/python links to /docs/go']);
});
