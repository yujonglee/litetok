import assert from 'node:assert/strict';
import { test } from 'node:test';
import { currentModels, publishedVersions, readSnapshot } from './registry.ts';

const versions = publishedVersions();

test('the latest snapshot has the data of the registry', () => {
  const latest = readSnapshot('latest.json');
  assert.deepEqual(
    latest.models,
    currentModels(),
    'run `mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:snapshot`',
  );
  assert.deepEqual(latest, readSnapshot(`${versions.at(-1)}.json`));
});

test('every version is kept, and every base is one of its models', () => {
  assert.deepEqual(
    versions,
    versions.map((_, i) => i + 1),
  );
  for (const version of versions) {
    const snapshot = readSnapshot(`${version}.json`);
    assert.equal(snapshot.version, version);
    const ids = snapshot.models.map((model) => model.id);
    assert.equal(new Set(ids).size, ids.length);
    for (const { base } of snapshot.models) assert(ids.includes(base), base);
  }
});
