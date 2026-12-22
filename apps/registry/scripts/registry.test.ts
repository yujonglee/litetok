import assert from 'node:assert/strict';
import { readdirSync } from 'node:fs';
import { dirname } from 'node:path';
import { test } from 'node:test';
import { currentSnapshot, latest, readSnapshot } from './registry.ts';

test('latest matches the validated Rust catalog byte for byte', () => {
  const { json, version } = readSnapshot();
  assert.equal(
    json,
    currentSnapshot()(version),
    'run mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:snapshot',
  );
});

test('only latest is published', () => {
  assert.deepEqual(readdirSync(dirname(latest)), ['latest.json']);
});
