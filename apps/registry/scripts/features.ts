import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';

const runtime = 'stopdividingbyfour-runtime';
const block = /^# BEGIN generated tokenizer features\r?\n[\s\S]*?^# END generated tokenizer features(?=\r?$)/m;
const featureRow = /^\| [^|\n]+(?= \| [^|\n]*`all-tokenizers`)/m;

function manifestWithFeatures(manifest: string, crate: string, ids: string[]) {
  if (!block.test(manifest)) throw new Error(`Missing generated tokenizer features in ${crate}`);
  const lines = ids.map((id) => {
    const key = id.includes('.') ? JSON.stringify(id) : id;
    const dependencies = crate === runtime ? [] : [`${runtime}/${id}`];
    return `${key} = ${JSON.stringify(dependencies)}`;
  });
  const newline = manifest.includes('\r\n') ? '\r\n' : '\n';
  const updated = manifest.replace(
    block,
    ['# BEGIN generated tokenizer features', ...lines, '# END generated tokenizer features'].join(newline),
  );

  const previous = parse(manifest).features as Record<string, string[]>;
  const { features } = parse(updated) as { features: Record<string, string[]> };
  const names = new Set<string>();
  for (const [key, dependencies] of Object.entries(features)) {
    // Cargo exposes both a-b and a_b as CARGO_FEATURE_A_B to the runtime build script.
    const name = key.toUpperCase().replaceAll('-', '_');
    if (names.has(name)) throw new Error(`Ambiguous Cargo feature ${key} in ${crate}`);
    names.add(name);
    for (const dependency of dependencies) {
      const target = dependency.startsWith(`${runtime}/`) ? dependency.slice(runtime.length + 1) : dependency;
      if (Object.hasOwn(previous, target) && !Object.hasOwn(features, target)) {
        throw new Error(`${crate} feature ${key} still references removed feature ${target}`);
      }
    }
  }
  return updated;
}

// Use the bundled directories, including disabled fits. A model alias or a
// tokenizer reusing another fit does not need a Cargo feature of its own.
export function tokenizerFeatureUpdates(crates: string) {
  const ids = readdirSync(join(crates, 'stopdividingbyfour-registry/tokenizers'), { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();
  if (!ids.length || ids.some((id) => !/^[a-z0-9_][a-z0-9_.-]*$/.test(id))) {
    throw new Error('Expected bundled tokenizer IDs usable as Cargo features');
  }

  const changes = new Map<string, string>();
  for (const crate of [runtime, 'stopdividingbyfour', 'stopdividingbyfour-ffi']) {
    const path = join(crates, crate, 'Cargo.toml');
    const manifest = readFileSync(path, 'utf8');
    const updated = manifestWithFeatures(manifest, crate, ids);
    if (manifest !== updated) changes.set(path, updated);
  }

  const path = join(crates, 'stopdividingbyfour/README.md');
  const readme = readFileSync(path, 'utf8');
  if (!featureRow.test(readme)) throw new Error('Missing per-tokenizer feature row');
  const updated = readme.replace(featureRow, '| ' + ids.map((id) => `\`${id}\``).join(', '));
  if (readme !== updated) changes.set(path, updated);
  return changes;
}
