import assert from 'node:assert/strict';
import { test } from 'node:test';
import { currentSnapshot, publishedVersions, readSnapshot } from './registry.ts';

const versions = publishedVersions();

test('latest and its pin match the validated Rust catalog byte for byte', () => {
  const version = versions.at(-1);
  assert(version);
  const latest = readSnapshot('latest.json');
  assert.equal(
    latest,
    currentSnapshot()(version),
    'run mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:snapshot',
  );
  assert.equal(latest, readSnapshot(`${version}.json`));
});

test('pinned revisions are consecutive', () => {
  assert.deepEqual(
    versions,
    versions.map((_, i) => i + 1),
  );
  for (const version of versions) {
    assert(readSnapshot(`${version}.json`).startsWith(`{"schema_major":1,"version":${version},`));
  }
});
