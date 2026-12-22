import assert from 'node:assert/strict';
import { test } from 'node:test';
import { choose, defaults, isVisible, readChoices } from './choices.ts';

test('syntax and runtime change independently', () => {
  const js = choose(defaults, 'syntax', 'js');
  assert.deepEqual(js, { ...defaults, syntax: 'js' });
  assert.deepEqual(choose(js, 'runtime', 'node'), { ...js, runtime: 'node' });
});

test('saved choices are restored and bad ones ignored', () => {
  const saved = { syntax: 'js', runtime: 'node' } as const;
  assert.deepEqual(readChoices(JSON.stringify(saved)), saved);
  for (const bad of [null, '{', 'null', '{"runtime":"deno","other":1}']) assert.deepEqual(readChoices(bad), defaults);
});

test('a panel shows for its syntax and runtime', () => {
  assert.equal(isVisible({ syntax: 'ts', runtime: 'wasm' }, defaults), true);
  assert.equal(isVisible({ syntax: 'ts', runtime: 'node' }, defaults), false);
  assert.equal(isVisible({ syntax: 'js', runtime: 'wasm' }, defaults), false);
});
