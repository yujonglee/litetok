import assert from 'node:assert/strict';
import { test } from 'node:test';
import { choose, defaults, isVisible, readChoices } from './choices.ts';

test('syntax and runtime change independently', () => {
  const js = choose(defaults, 'syntax', 'js');
  assert.deepEqual(js, { ...defaults, syntax: 'js' });
  assert.deepEqual(choose(js, 'runtime', 'node'), { ...js, runtime: 'node' });
});

test('JavaScript and TypeScript carry over between guides and the reference', () => {
  const js = choose(defaults, 'language', 'js');
  assert.equal(js.syntax, 'js');
  assert.equal(choose(js, 'syntax', 'ts').language, 'ts');
  assert.equal(choose(js, 'language', 'rust').syntax, 'js');
});

test('saved choices are restored and bad ones ignored', () => {
  const saved = { language: 'rust', syntax: 'js', runtime: 'node' } as const;
  assert.deepEqual(readChoices(JSON.stringify(saved)), saved);
  for (const bad of [null, '{', 'null', '{"runtime":"deno","other":1}']) assert.deepEqual(readChoices(bad), defaults);
});

test('a panel shows for its code and runtime', () => {
  assert.equal(isVisible({ codes: 'ts', runtime: 'node' }, 'ts', 'wasm'), false);
  assert.equal(isVisible({ codes: 'js ts' }, 'js', 'node'), true);
  assert.equal(isVisible({ codes: 'python' }, 'js', 'node'), false);
});
