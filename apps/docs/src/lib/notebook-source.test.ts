import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { expandSnippets } from '../../plugins/notebook-source.ts';

test('expanding a snippet preserves the runnable fence and tracks its input for Vite', () => {
  const file = fileURLToPath(new URL('../snippets/notebook/quickstart.ts', import.meta.url));
  const watched: string[] = [];
  const fence = (body: string) => ['```ts run id=demo', body, '```'].join('\n');
  const expanded = expandSnippets(fence('<<< notebook/quickstart.ts'), (path) => watched.push(path));
  assert.equal(expanded, fence(readFileSync(file, 'utf8').trimEnd()));
  assert.deepEqual(watched, [file]);
});

test('snippet includes fail on missing files and paths outside the snippet directory', () => {
  assert.throws(() => expandSnippets('<<< notebook/missing.ts'), /missing\.ts/);
  assert.throws(() => expandSnippets('<<< ../lib/kernel.ts'), /Invalid snippet path/);
});
