import { renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tokenizerFeatureUpdates } from './features.ts';
import { currentSnapshot, latest, readSnapshot } from './registry.ts';

const snapshot = currentSnapshot();
const { json, version } = readSnapshot();
const changes = tokenizerFeatureUpdates(join(import.meta.dirname, '../../../crates'));
if (json !== snapshot(version)) {
  if (version === 0xffffffff) throw new Error('Snapshot version exhausted');
  changes.set(latest, snapshot(version + 1));
}

for (const [path, content] of changes) {
  const temporary = `${path}.${process.pid}.tmp`;
  writeFileSync(temporary, content);
  renameSync(temporary, path);
  console.log(path === latest ? `Updated latest to version ${version + 1}` : `Updated ${path}`);
}
