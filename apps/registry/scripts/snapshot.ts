import { renameSync, writeFileSync } from 'node:fs';
import { currentSnapshot, latest, readSnapshot } from './registry.ts';

const snapshot = currentSnapshot();
const { json, version } = readSnapshot();
if (json !== snapshot(version)) {
  if (version === 0xffffffff) throw new Error('Snapshot version exhausted');
  const temporary = `${latest}.${process.pid}.tmp`;
  writeFileSync(temporary, snapshot(version + 1));
  renameSync(temporary, latest);
  console.log(`Updated latest to version ${version + 1}`);
}
