import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

test('favicon and social card use both halves of the site logo', () => {
  const halves = [...read('../assets/logo.svg').matchAll(/<path\b[^>]*\sd="([^"]+)"/g)];
  assert.equal(halves.length, 2);
  const path = halves.map(([, d]) => d).join('');
  for (const file of ['../../public/favicon.svg', '../components/SocialCard.tsx']) {
    assert.ok(
      read(file).includes(`d="${path}"`),
      `Update the logo in ${file} and regenerate favicon-256.png manually.`,
    );
  }
});

test('favicon repeats the light and dark --primary values', () => {
  const primary = [...read('../../../../packages/ui/src/styles/globals.css').matchAll(/--primary: (#[0-9a-f]{6});/g)];
  const favicon = [...read('../../public/favicon.svg').matchAll(/color: (#[0-9a-f]{6})/g)];
  assert.equal(primary.length, 2);
  assert.deepEqual(
    favicon.map(([, color]) => color),
    primary.map(([, color]) => color),
  );
});
