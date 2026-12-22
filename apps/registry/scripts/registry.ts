import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { snapshotPath } from '../config.ts';

export const published = join(import.meta.dirname, '../public', snapshotPath);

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

export function readSnapshot(name: string): string {
  return readFileSync(join(published, name), 'utf8');
}

export function publishedVersions(): number[] {
  return readdirSync(published)
    .filter((name) => /^\d+\.json$/.test(name))
    .map((name) => Number.parseInt(name, 10))
    .sort((a, b) => a - b);
}
