import assert from 'node:assert/strict';
import { test } from 'node:test';
import bench from '../../data/bench.json' with { type: 'json' };
import { snapshotStatus } from './provenance.ts';

test('snapshot notes distinguish legacy captures and changes to model, corpus or engines', () => {
  const measuredAt = bench.measuredAt;
  const corpusSha256 = bench.heldOut.corpusSha256;
  const model = { weightCount: 23, weightsSha256: 'c'.repeat(64), corpusSha256 };
  const current = { ...model, versions: bench.versions };
  const provenance = { ...model, commit: 'a'.repeat(40), dirty: false };
  const snapshot = { ...bench, provenance };

  const legacy = snapshotStatus({ measuredAt }, current);
  assert.equal(legacy.stale, true);
  assert.ok(legacy.note.includes(measuredAt.slice(0, 10)));
  const fresh = snapshotStatus(snapshot, current);
  assert.equal(fresh.stale, false);
  assert.ok(fresh.note.includes(provenance.commit.slice(0, 12)));
  assert.equal(snapshotStatus({ ...snapshot, provenance: {} }, current).stale, true);
  assert.equal(snapshotStatus({ measuredAt, provenance }, model).stale, false);
  assert.equal(snapshotStatus(snapshot, { ...current, weightCount: 24 }).stale, true);
  assert.equal(snapshotStatus(snapshot, { ...current, weightsSha256: 'd'.repeat(64) }).stale, true);
  assert.equal(snapshotStatus(snapshot, { ...current, corpusSha256: 'b'.repeat(64) }).stale, true);
  assert.equal(snapshotStatus({ ...snapshot, heldOut: { corpusSha256: 'b'.repeat(64) } }, current).stale, true);
  assert.equal(snapshotStatus({ ...snapshot, versions: {} }, current).stale, true);
  const versions = { ...current.versions, tokenizers: { version: 'different' } };
  assert.equal(snapshotStatus(snapshot, { ...current, versions }).stale, true);
});
