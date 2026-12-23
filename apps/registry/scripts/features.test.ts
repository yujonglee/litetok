import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { parse } from 'smol-toml';
import { tokenizerFeatureUpdates } from './features.ts';

test('checked-in Cargo features and README match the bundled fits', () => {
  const changes = tokenizerFeatureUpdates(join(import.meta.dirname, '../../../crates'));
  assert.deepEqual(
    [...changes.keys()],
    [],
    'run mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:snapshot',
  );
});

test('a new bundled fit updates the three feature lists and README once', (t) => {
  const crates = mkdtempSync(join(tmpdir(), 'tokenizer-features-'));
  t.after(() => rmSync(crates, { recursive: true, force: true }));
  const tokenizers = join(crates, 'stopdividingbyfour-registry/tokenizers');
  mkdirSync(join(tokenizers, 'new-1.5'), { recursive: true });
  const runtime = 'stopdividingbyfour-runtime';
  const targets = [runtime, 'stopdividingbyfour', 'stopdividingbyfour-ffi'];
  for (const crate of targets) {
    mkdirSync(join(crates, crate));
    writeFileSync(
      join(crates, crate, 'Cargo.toml'),
      `[features]
all-tokenizers = []
# BEGIN generated tokenizer features
obsolete = []
# END generated tokenizer features
alias = ["new-1.5"]
`,
    );
  }
  const readme = join(crates, 'stopdividingbyfour/README.md');
  writeFileSync(readme, '| `obsolete` | that tokenizer alone, when `all-tokenizers` is off |\n');

  const changes = tokenizerFeatureUpdates(crates);
  assert.equal(changes.size, 4);
  for (const crate of targets) {
    const manifest = changes.get(join(crates, crate, 'Cargo.toml'))!;
    assert.deepEqual(
      { ...(parse(manifest).features as Record<string, string[]>) },
      {
        'all-tokenizers': [],
        'new-1.5': crate === runtime ? [] : [`${runtime}/new-1.5`],
        alias: ['new-1.5'],
      },
    );
  }
  assert.equal(changes.get(readme), '| `new-1.5` | that tokenizer alone, when `all-tokenizers` is off |\n');
  for (const [path, content] of changes) writeFileSync(path, content);
  assert.equal(tokenizerFeatureUpdates(crates).size, 0);

  mkdirSync(join(tokenizers, 'new_1.5'));
  assert.throws(() => tokenizerFeatureUpdates(crates), /Ambiguous Cargo feature/);

  rmSync(join(tokenizers, 'new-1.5'), { recursive: true });
  assert.throws(() => tokenizerFeatureUpdates(crates), /alias still references removed feature new-1\.5/);
});
