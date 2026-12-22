import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { snapshotPath } from '../config.ts';

export const latest = join(import.meta.dirname, '../public', snapshotPath, 'latest.json');

// Keep integer spellings (including u64 audio parameters) intact. The runtime
// build script generates and validates this projection alongside its Rust tables.
export function currentSnapshot(): (version: number) => string {
  const data = execFileSync(
    'cargo',
    ['run', '--locked', '--quiet', '-p', 'stopdividingbyfour-runtime', '--example', 'snapshot'],
    {
      cwd: join(import.meta.dirname, '../../..'),
      encoding: 'utf8',
      maxBuffer: 4 * 1024 * 1024,
    },
  );
  const header = '{"schema_major":1,"version":1,';
  if (!data.startsWith(header)) throw new Error('Unexpected snapshot schema');
  return (version) => `{"schema_major":1,"version":${version},${data.slice(header.length)}`;
}

export function readSnapshot() {
  const json = readFileSync(latest, 'utf8');
  const { version }: { version: number } = JSON.parse(json);
  if (!Number.isInteger(version) || version < 1 || version > 0xffffffff) throw new Error('Invalid snapshot version');
  return { json, version };
}
