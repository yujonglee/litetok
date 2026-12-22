import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

test('favicon repeats the light and dark --primary values', () => {
  const primary = [...read('../../../../packages/ui/src/styles/globals.css').matchAll(/--primary: (#[0-9a-f]{6});/g)];
  const favicon = [...read('../../public/favicon.svg').matchAll(/color: (#[0-9a-f]{6})/g)];
  assert.equal(primary.length, 2);
  assert.deepEqual(
    favicon.map(([, color]) => color),
    primary.map(([, color]) => color),
  );
});
