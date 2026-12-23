import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { parse } from 'smol-toml'

test('Cargo features and the facade README cover the registry tokenizers', () => {
  const tokenizers = readdirSync('crates/stopdividingbyfour-registry/tokenizers', { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort()

  const runtime = 'stopdividingbyfour-runtime'
  for (const crate of [runtime, 'stopdividingbyfour', 'stopdividingbyfour-ffi']) {
    const manifest = readFileSync(`crates/${crate}/Cargo.toml`, 'utf8')
    const { features } = parse(manifest) as { features: Record<string, string[]> }
    for (const id of tokenizers) {
      const expected = crate === runtime ? [] : [`${runtime}/${id}`]
      assert.deepEqual(features[id], expected, `${crate} feature ${id}`)
    }
    // This compatibility alias has no registry directory of its own.
    assert.deepEqual(features['claude-sonnet-5-5'], ['claude-4.7-5.x'], `${crate} Claude alias`)
  }

  const readme = readFileSync('crates/stopdividingbyfour/README.md', 'utf8')
  const row = readme.match(/^\| ([^|\n]+) \| .*`all-tokenizers`/m)
  assert.ok(row, 'Missing per-tokenizer feature row')
  const documented = Array.from(row[1]!.matchAll(/`([^`]+)`/g), ([, id]) => id).sort()
  assert.deepEqual(documented, tokenizers)
  assert.match(readme, /^\| `sniff` \(default\) \|/m)
})
